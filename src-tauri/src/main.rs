#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(any(windows, test))]
mod bootstrap;
#[cfg(any(windows, test))]
mod protocol;
#[cfg(any(windows, test))]
mod settings;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Bloxlane runs on Windows only.");
}
