use std::{collections::HashSet, path::Path};

use anyhow::{bail, ensure, Context, Result};

pub const PLAYER: &str = "RobloxPlayerBeta.exe";

#[derive(Clone)]
struct Package {
    name: String,
    md5: String,
    packed: u64,
    unpacked: u64,
    destination: &'static str,
}

fn version_id(value: &str) -> bool {
    value
        .strip_prefix("version-")
        .is_some_and(|id| id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn destination(name: &str) -> Result<Option<&'static str>> {
    Ok(Some(match name {
        "RobloxApp.zip" | "Libraries.zip" | "redist.zip" | "WebView2.zip" => "",
        "shaders.zip" => "shaders",
        "ssl.zip" => "ssl",
        "content-avatar.zip" => "content/avatar",
        "content-configs.zip" => "content/configs",
        "content-fonts.zip" => "content/fonts",
        "content-models.zip" => "content/models",
        "content-sky.zip" => "content/sky",
        "content-sounds.zip" => "content/sounds",
        "content-textures2.zip" => "content/textures",
        "content-textures3.zip" => "PlatformContent/pc/textures",
        "content-terrain.zip" => "PlatformContent/pc/terrain",
        "content-platform-fonts.zip" => "PlatformContent/pc/fonts",
        "content-platform-dictionaries.zip" => "PlatformContent/pc/shared_compression_dictionaries",
        "extracontent-luapackages.zip" => "ExtraContent/LuaPackages",
        "extracontent-translations.zip" => "ExtraContent/translations",
        "extracontent-models.zip" => "ExtraContent/models",
        "extracontent-textures.zip" => "ExtraContent/textures",
        "extracontent-places.zip" => "ExtraContent/places",
        "RobloxPlayerInstaller.exe" | "WebView2RuntimeInstaller.zip" => return Ok(None),
        _ => bail!("Unsupported Roblox package: {name}"),
    }))
}

fn parse_manifest(text: &str) -> Result<Vec<Package>> {
    let mut lines = text.lines();
    ensure!(
        lines.next() == Some("v0"),
        "Unsupported Roblox package manifest"
    );
    let mut names = HashSet::new();
    let mut packages = Vec::new();
    while let Some(name) = lines.next() {
        ensure!(names.insert(name), "Duplicate Roblox package: {name}");
        let md5 = lines.next().context("Missing package digest")?;
        ensure!(
            md5.len() == 32 && md5.bytes().all(|c| c.is_ascii_hexdigit()),
            "Invalid package digest"
        );
        let packed = lines
            .next()
            .context("Missing package size")?
            .parse::<u64>()?;
        let unpacked = lines
            .next()
            .context("Missing extract size")?
            .parse::<u64>()?;
        ensure!(packed != 0, "Empty Roblox package: {name}");
        if let Some(destination) = destination(name)? {
            packages.push(Package {
                name: name.into(),
                md5: md5.into(),
                packed,
                unpacked,
                destination,
            });
        }
    }
    ensure!(
        names.contains("RobloxApp.zip"),
        "Roblox player is missing from the manifest"
    );
    Ok(packages)
}

fn extract(archive: &Path, root: &Path, limit: u64) -> Result<()> {
    use std::{fs, io, path::Component};

    let mut zip = zip::ZipArchive::new(fs::File::open(archive)?)?;
    let mut written = 0;
    for index in 0..zip.len() {
        let entry = zip.by_index(index)?;
        let name = entry
            .name()
            .strip_prefix('\\')
            .unwrap_or_else(|| entry.name());
        let name = name.replace('\\', "/");
        if name.is_empty() && entry.is_dir() {
            continue;
        }
        let path = Path::new(&name);
        ensure!(
            !entry.is_symlink()
                && !name.is_empty()
                && path.components().all(|part| {
                    matches!(part, Component::Normal(name) if !name.to_string_lossy().contains([':', '\0'])
                        && !name.to_string_lossy().ends_with([' ', '.']))
                }),
            "Unsafe file in Roblox package"
        );
        let target = root.join(path);
        if entry.is_dir() {
            fs::create_dir_all(target)?;
        } else {
            let remaining = limit - written;
            ensure!(
                entry.size() <= remaining,
                "Roblox package exceeds extract size"
            );
            fs::create_dir_all(target.parent().context("Missing package directory")?)?;
            written += io::copy(
                &mut io::Read::take(entry, remaining.saturating_add(1)),
                &mut fs::File::create(target)?,
            )?;
            ensure!(written <= limit, "Roblox package exceeds extract size");
        }
    }
    Ok(())
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{path::PathBuf, time::Duration};

    use futures_util::{stream, StreamExt, TryStreamExt};
    use serde::Deserialize;
    use tokio::{fs, io::AsyncWriteExt};

    pub enum InstallProgress {
        Checking,
        Downloading { downloaded: u64, total: u64 },
        Extracting,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Version {
        client_version_upload: String,
    }

    async fn download(
        http: &reqwest::Client,
        base: &str,
        dir: &Path,
        package: Package,
    ) -> Result<u64> {
        let mut response = http
            .get(format!("{base}-{}", package.name))
            .timeout(Duration::from_secs(600))
            .send()
            .await?
            .error_for_status()?;
        let mut file = fs::File::create(dir.join(&package.name)).await?;
        let mut md5 = md5::Context::new();
        let mut bytes = 0;
        while let Some(chunk) = response.chunk().await? {
            bytes += chunk.len() as u64;
            ensure!(
                bytes <= package.packed,
                "Roblox package exceeds download size"
            );
            md5.consume(&chunk);
            file.write_all(&chunk).await?;
        }
        file.flush().await?;
        ensure!(
            bytes == package.packed
                && format!("{:x}", md5.finalize()).eq_ignore_ascii_case(&package.md5),
            "Roblox package checksum or size did not match: {}",
            package.name
        );
        Ok(bytes)
    }

    pub async fn install(
        root: &Path,
        channel: &str,
        progress: impl Fn(InstallProgress),
    ) -> Result<(PathBuf, bool)> {
        progress(InstallProgress::Checking);
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let mut url =
            "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer".to_string();
        if !channel.eq_ignore_ascii_case("production") && !channel.eq_ignore_ascii_case("live") {
            url.push_str(&format!("/channel/{}", channel.to_ascii_lowercase()));
        }
        let version: Version = http
            .get(url)
            .send()
            .await
            .context("Check Roblox client version")?
            .error_for_status()
            .context("Roblox update channel unavailable")?
            .json()
            .await
            .context("Read Roblox client version")?;
        let version = version.client_version_upload;
        ensure!(version_id(&version), "Invalid Roblox client version");
        let versions = root.join("Versions");
        let installed = versions.join(&version);
        if installed.join(PLAYER).is_file() && installed.join("AppSettings.xml").is_file() {
            return Ok((installed, false));
        }

        let base = format!("https://setup.rbxcdn.com/channel/common/{version}");
        let manifest = http
            .get(format!("{base}-rbxPkgManifest.txt"))
            .send()
            .await?
            .error_for_status()?
            .text()
            .await
            .context("Read Roblox package manifest")?;
        let packages = parse_manifest(&manifest)?;
        let total = packages.iter().map(|package| package.packed).sum();
        fs::create_dir_all(&versions).await?;
        let stage = tempfile::tempdir_in(&versions)?;
        let archives = stage.path().join("archives");
        let player = stage.path().join("player");
        fs::create_dir(&archives).await?;
        progress(InstallProgress::Downloading {
            downloaded: 0,
            total,
        });

        {
            let downloads = stream::iter(packages.clone())
                .map(|package| download(&http, &base, &archives, package))
                .buffer_unordered(5);
            futures_util::pin_mut!(downloads);
            let mut downloaded = 0;
            while let Some(bytes) = downloads.try_next().await? {
                downloaded += bytes;
                progress(InstallProgress::Downloading { downloaded, total });
            }
        }

        progress(InstallProgress::Extracting);
        let files = packages
            .into_iter()
            .map(|p| {
                (
                    archives.join(p.name),
                    player.join(p.destination),
                    p.unpacked,
                )
            })
            .collect::<Vec<_>>();
        tokio::task::spawn_blocking(move || {
            for (archive, destination, unpacked) in files {
                extract(&archive, &destination, unpacked)
                    .with_context(|| format!("Extract {}", archive.display()))?;
            }
            Ok::<(), anyhow::Error>(())
        })
        .await??;
        ensure!(
            player.join(PLAYER).is_file(),
            "Missing Roblox player executable after extraction"
        );
        fs::write(
            player.join("AppSettings.xml"),
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n<ContentFolder>content</ContentFolder>\r\n<BaseUrl>https://www.roblox.com</BaseUrl>\r\n</Settings>\r\n",
        ).await?;
        if installed.exists() {
            fs::remove_dir_all(&installed)
                .await
                .context("Replace incomplete Roblox install")?;
        }
        fs::rename(player, &installed)
            .await
            .context("Publish updated Roblox install")?;
        Ok((installed, true))
    }

    pub async fn remove_old_versions(current: &Path) {
        let Some(parent) = current.parent() else {
            return;
        };
        let Ok(mut dirs) = fs::read_dir(parent).await else {
            return;
        };
        while let Ok(Some(entry)) = dirs.next_entry().await {
            if entry.path() != current
                && entry.file_name().to_str().is_some_and(version_id)
                && entry.file_type().await.is_ok_and(|kind| kind.is_dir())
            {
                let _ = fs::remove_dir_all(entry.path()).await;
            }
        }
    }
}

#[cfg(windows)]
pub use windows::{install, remove_old_versions, InstallProgress};

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Write};

    #[test]
    fn parses_live_manifest_shape_and_installs_known_packages_only() {
        let hash = "5cd5a9a4bcda3f8982223926f51f8b2e";
        let text = format!("v0\r\nRobloxApp.zip\r\n{hash}\r\n123\r\n456\r\ncontent-textures3.zip\r\n{hash}\r\n10\r\n20\r\nRobloxPlayerInstaller.exe\r\n{hash}\r\n2\r\n2\r\n");
        let packages = parse_manifest(&text).unwrap();
        assert_eq!(packages.len(), 2);
        assert_eq!(
            (
                packages[0].name.as_str(),
                packages[0].md5.as_str(),
                packages[0].packed,
                packages[0].unpacked
            ),
            ("RobloxApp.zip", hash, 123, 456)
        );
        assert_eq!(packages[1].destination, "PlatformContent/pc/textures");
        assert!(parse_manifest("v0\nRobloxApp.zip\nnope\n123").is_err());
        assert!(parse_manifest(&text.replace("content-textures3.zip", "../unknown.zip")).is_err());
        assert!(version_id("version-70bb79661b974de9"));
        assert!(!version_id("version-../wrong"));
    }

    #[test]
    fn extracts_only_bounded_files_inside_destination() {
        let folder = tempfile::tempdir().unwrap();
        let archive = folder.path().join("package.zip");
        let client = format!("\\content\\{PLAYER}");
        for entry in [client.as_str(), "../escape", "\\..\\escape", "name:stream"] {
            let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
            zip.start_file(entry, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"client").unwrap();
            zip.finish().unwrap();
            let root = folder.path().join("version");
            if entry == client {
                assert!(extract(&archive, &root, 5).is_err());
                extract(&archive, &root, 6).unwrap();
                assert_eq!(
                    fs::read(root.join("content").join(PLAYER)).unwrap(),
                    b"client"
                );
            } else {
                assert!(extract(&archive, &root, 6).is_err());
            }
        }
    }
}
