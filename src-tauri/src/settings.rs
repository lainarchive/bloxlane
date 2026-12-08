use std::{fs, io::Write, path::Path};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::protocol::valid_channel;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsApi {
    #[default]
    Automatic,
    D3d11,
    Vulkan,
    OpenGl,
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Normal,
    AboveNormal,
    High,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub channel: String,
    pub graphics_api: GraphicsApi,
    pub msaa: Option<u8>,
    pub texture_quality: Option<u8>,
    pub disable_dpi_scale: bool,
    pub grass_distance: Option<u16>,
    pub priority: Priority,
    pub close_on_launch: bool,
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channel: "production".into(),
            graphics_api: GraphicsApi::default(),
            msaa: None,
            texture_quality: None,
            disable_dpi_scale: false,
            grass_distance: None,
            priority: Priority::default(),
            close_on_launch: false,
            theme: Theme::default(),
        }
    }
}

impl Settings {
    fn validate(&self) -> Result<()> {
        ensure!(
            valid_channel(&self.channel),
            "Enter a valid Roblox channel (for example, production)"
        );
        ensure!(
            self.msaa.is_none_or(|n| [1, 2, 4, 8].contains(&n)),
            "MSAA must be 1, 2, 4 or 8"
        );
        ensure!(
            self.texture_quality.is_none_or(|n| n <= 3),
            "Texture quality must be between 0 and 3"
        );
        ensure!(
            self.grass_distance.is_none_or(|n| n <= 1000),
            "Grass distance must be between 0 and 1000"
        );
        Ok(())
    }

    pub fn load(root: &Path) -> Result<Self> {
        match fs::read(root.join("settings.json")) {
            Ok(bytes) => {
                let settings: Self =
                    serde_json::from_slice(&bytes).context("Read Bloxlane settings")?;
                settings.validate()?;
                Ok(settings)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).context("Read Bloxlane settings"),
        }
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        self.validate()?;
        write_json(root, "settings.json", self).context("Save Bloxlane settings")
    }

    pub fn apply(&self, version_dir: &Path) -> Result<()> {
        write_json(
            &version_dir.join("ClientSettings"),
            "ClientAppSettings.json",
            &self.flags(),
        )
        .context("Write Roblox client settings")
    }

    fn flags(&self) -> Map<String, Value> {
        let mut flags = Map::new();
        let api = match self.graphics_api {
            GraphicsApi::Automatic => None,
            GraphicsApi::D3d11 => Some("FFlagDebugGraphicsPreferD3D11"),
            GraphicsApi::Vulkan => Some("FFlagDebugGraphicsPreferVulkan"),
            GraphicsApi::OpenGl => Some("FFlagDebugGraphicsPreferOpenGL"),
        };
        if let Some(flag) = api {
            flags.insert(flag.into(), true.into());
        }
        if let Some(msaa) = self.msaa {
            flags.insert("FIntDebugForceMSAASamples".into(), msaa.into());
        }
        if let Some(quality) = self.texture_quality {
            flags.insert("DFFlagTextureQualityOverrideEnabled".into(), true.into());
            flags.insert("DFIntTextureQualityOverride".into(), quality.into());
        }
        if self.disable_dpi_scale {
            flags.insert("DFFlagDisableDPIScale".into(), true.into());
        }
        if let Some(distance) = self.grass_distance {
            flags.insert("FIntFRMMinGrassDistance".into(), distance.into());
            flags.insert("FIntFRMMaxGrassDistance".into(), distance.into());
        }
        flags
    }
}

fn write_json(dir: &Path, name: &str, value: &impl Serialize) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    writeln!(file)?;
    file.persist(dir.join(name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_selected_allowlisted_flags_are_written() {
        let folder = tempfile::tempdir().unwrap();
        let settings = Settings {
            graphics_api: GraphicsApi::Vulkan,
            msaa: Some(2),
            texture_quality: Some(0),
            disable_dpi_scale: true,
            grass_distance: Some(0),
            priority: Priority::High,
            ..Settings::default()
        };
        settings.save(folder.path()).unwrap();
        Settings::load(folder.path())
            .unwrap()
            .apply(folder.path())
            .unwrap();
        let path = folder.path().join("ClientSettings/ClientAppSettings.json");
        let value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "FFlagDebugGraphicsPreferVulkan": true,
                "FIntDebugForceMSAASamples": 2,
                "DFFlagTextureQualityOverrideEnabled": true,
                "DFIntTextureQualityOverride": 0,
                "DFFlagDisableDPIScale": true,
                "FIntFRMMinGrassDistance": 0,
                "FIntFRMMaxGrassDistance": 0
            })
        );
        Settings::default().apply(folder.path()).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap().trim(), "{}");
    }
}
