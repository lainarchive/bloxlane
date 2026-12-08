# Bloxlane

Bloxlane is an unofficial Roblox launcher for Windows 10 and 11. It downloads the player from Roblox, then skips the download and extraction when your client is current.

Get the portable executable or the installer from [Releases](https://github.com/lainarchive/bloxlane/releases). The portable build needs Microsoft Edge WebView2. To use Play buttons on the Roblox website, enable browser links in Bloxlane’s Settings. This changes the Roblox link handler for your Windows account. To switch back, reinstall the official Roblox launcher.

Tweaks include graphics API, MSAA, textures, grass distance, DPI scaling, and Windows process priority. Lower graphics settings can help if the GPU is the bottleneck; results depend on the game and the PC. For the FPS cap, use **Maximum Frame Rate** in Roblox itself.

On Windows, run `npm ci` then `npm run tauri -- dev` to work on the launcher. Build a portable executable and installer with `npm run tauri -- build`. Run the Rust tests on Windows or Linux with `cargo test --manifest-path src-tauri/Cargo.toml`.
