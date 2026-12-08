use std::{
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
};

use anyhow::{Context, Result};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_NO_MORE_FILES, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
        Threading::{SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS},
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

use crate::{
    bootstrap::{self, InstallProgress, PLAYER},
    protocol,
    settings::{Priority, Settings},
};

const PROTOCOLS: [&str; 2] = ["roblox-player", "roblox"];
const EVENT: &str = "launch-progress";
type CommandResult<T> = std::result::Result<T, String>;

#[derive(Clone, Default, Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Progress {
    #[default]
    Idle,
    Checking,
    Downloading {
        downloaded: u64,
        total: u64,
    },
    Extracting,
    Starting,
    Started {
        warning: Option<String>,
    },
    Error {
        message: String,
    },
}

struct Launcher {
    root: PathBuf,
    progress: Mutex<Progress>,
    launch: tokio::sync::Mutex<()>,
}

impl Launcher {
    fn report(&self, app: &AppHandle, progress: Progress) {
        if let Ok(mut latest) = self.progress.lock() {
            *latest = progress.clone();
        }
        let _ = app.emit(EVENT, progress);
    }
}

fn public_error(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[tauri::command]
fn get_settings(state: State<'_, Launcher>) -> CommandResult<Settings> {
    Settings::load(&state.root).map_err(public_error)
}

#[tauri::command]
fn save_settings(settings: Settings, state: State<'_, Launcher>) -> CommandResult<()> {
    settings.save(&state.root).map_err(public_error)
}

#[tauri::command]
fn get_progress(state: State<'_, Launcher>) -> CommandResult<Progress> {
    state
        .progress
        .lock()
        .map(|progress| progress.clone())
        .map_err(|error| error.to_string())
}

fn registry_path(scheme: &str) -> String {
    format!(r"Software\Classes\{scheme}")
}

fn registry_command() -> Result<String> {
    let exe = std::env::current_exe().context("Find Bloxlane executable")?;
    Ok(format!("\"{}\" \"%1\"", exe.display()))
}

#[tauri::command]
fn browser_links_registered() -> CommandResult<bool> {
    let command = registry_command().map_err(public_error)?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    Ok(PROTOCOLS.iter().all(|scheme| {
        hkcu.open_subkey(format!(r"{}\shell\open\command", registry_path(scheme)))
            .and_then(|key| key.get_value::<String, _>(""))
            .is_ok_and(|value| value == command)
    }))
}

#[tauri::command]
fn register_browser_links() -> CommandResult<()> {
    let command = registry_command().map_err(public_error)?;
    let result = (|| -> std::io::Result<()> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        for scheme in PROTOCOLS {
            let (key, _) = hkcu.create_subkey(registry_path(scheme))?;
            key.set_value("", &"URL:Roblox")?;
            key.set_value("URL Protocol", &"")?;
            key.create_subkey(r"shell\open\command")?
                .0
                .set_value("", &command)?;
        }
        Ok(())
    })();
    result
        .context("Register Roblox browser links for this Windows user")
        .map_err(public_error)
}

fn set_priority(child: &Child, priority: Priority) -> std::io::Result<()> {
    let class = match priority {
        Priority::Normal => return Ok(()),
        Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
        Priority::High => HIGH_PRIORITY_CLASS,
    };
    if unsafe { SetPriorityClass(child.as_raw_handle(), class) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn player_running() -> bool {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut has_entry = Process32FirstW(snapshot, &mut entry) != 0;
        let running = loop {
            if !has_entry {
                break GetLastError() != ERROR_NO_MORE_FILES;
            }
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case(PLAYER) {
                break true;
            }
            has_entry = Process32NextW(snapshot, &mut entry) != 0;
        };
        CloseHandle(snapshot);
        running
    }
}

fn start_player(
    version: &Path,
    uri: Option<&protocol::LaunchUri<'_>>,
    priority: Priority,
) -> Result<Option<String>> {
    let mut command = Command::new(version.join(PLAYER));
    command.current_dir(version);
    if let Some(uri) = uri {
        command.arg(uri.argument);
    }
    let child = command.spawn().context("Start Roblox Player")?;
    Ok(set_priority(&child, priority)
        .err()
        .map(|error| format!("Roblox started, but Windows would not change its priority: {error}")))
}

async fn launch_player(app: &AppHandle, state: &Launcher, uri: Option<&str>) -> CommandResult<()> {
    let _launch = state.launch.lock().await;
    let result = async {
        let uri = uri.map(protocol::parse).transpose()?;
        let settings = Settings::load(&state.root)?;
        let channel = uri
            .as_ref()
            .and_then(|link| link.channel)
            .unwrap_or(&settings.channel);
        let (version, updated) = bootstrap::install(&state.root, channel, |stage| {
            let progress = match stage {
                InstallProgress::Checking => Progress::Checking,
                InstallProgress::Downloading { downloaded, total } => {
                    Progress::Downloading { downloaded, total }
                }
                InstallProgress::Extracting => Progress::Extracting,
            };
            state.report(app, progress);
        })
        .await?;
        if updated && !player_running() {
            bootstrap::remove_old_versions(&version).await;
        }
        state.report(app, Progress::Starting);
        settings.apply(&version)?;
        let warning = start_player(&version, uri.as_ref(), settings.priority)?;
        let close = settings.close_on_launch && warning.is_none();
        state.report(app, Progress::Started { warning });
        if close {
            app.exit(0);
        } else if let Some(window) = uri.and_then(|_| app.get_webview_window("main")) {
            let _ = window.minimize();
        }
        Ok::<(), anyhow::Error>(())
    }
    .await;
    result.map_err(|error| {
        let message = public_error(error);
        state.report(
            app,
            Progress::Error {
                message: message.clone(),
            },
        );
        message
    })
}

#[tauri::command]
async fn launch(app: AppHandle, state: State<'_, Launcher>) -> CommandResult<()> {
    launch_player(&app, &state, None).await
}

fn request_link_launch(app: AppHandle, uri: String) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<Launcher>();
        let _ = launch_player(&app, &state, Some(&uri)).await;
    });
}

fn link_argument(mut args: impl Iterator<Item = String>) -> Option<String> {
    args.nth(1).filter(|arg| protocol::is_roblox_uri(arg))
}

pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            if let Some(uri) = link_argument(args.into_iter()) {
                request_link_launch(app.clone(), uri);
            }
        }))
        .setup(|app| {
            let root = app.path().local_data_dir()?.join("Bloxlane");
            app.manage(Launcher {
                root,
                progress: Mutex::default(),
                launch: tokio::sync::Mutex::default(),
            });
            if let Some(uri) = link_argument(std::env::args()) {
                request_link_launch(app.handle().clone(), uri);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_progress,
            browser_links_registered,
            register_browser_links,
            launch
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Bloxlane could not start: {error}");
        std::process::exit(1);
    }
}
