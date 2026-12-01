use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_NAME: &str = "Desklin";
pub const ANIMATION_BASE_SPEED: f32 = 0.6;

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub pet: Option<String>,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default = "default_follow")]
    pub follow_cursor: bool,
    #[serde(default = "default_animation_speed")]
    pub animation_speed: f32,
    #[serde(default)]
    pub speed_revision: u8,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default)]
    pub single_instance: bool,
    #[serde(default = "default_true")]
    pub allow_jump: bool,
    #[serde(default = "default_true")]
    pub allow_wave: bool,
    #[serde(default = "default_true")]
    pub allow_review: bool,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
}

fn default_scale() -> f32 {
    1.0
}

fn default_follow() -> bool {
    true
}

fn default_animation_speed() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pet: None,
            scale: 1.0,
            follow_cursor: true,
            animation_speed: 1.0,
            speed_revision: 1,
            click_through: false,
            single_instance: false,
            allow_jump: true,
            allow_wave: true,
            allow_review: true,
            x: None,
            y: None,
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        let mut cfg: Config = fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        if cfg.speed_revision == 0 {
            if (cfg.animation_speed - 1.0).abs() > 0.0005 {
                cfg.animation_speed =
                    (cfg.animation_speed / ANIMATION_BASE_SPEED).clamp(0.5, 2.0);
            }
            cfg.speed_revision = 1;
        }
        cfg.scale = cfg.scale.clamp(0.5, 2.0);
        cfg.animation_speed = cfg.animation_speed.clamp(0.5, 2.0);
        cfg
    }

    pub fn effective_animation_speed(&self) -> f32 {
        self.animation_speed * ANIMATION_BASE_SPEED
    }

    pub fn save(&self, path: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }
}

#[derive(Clone)]
pub struct Paths {
    data_dir: PathBuf,
}

impl Paths {
    pub fn new() -> Result<Self, String> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        let data_dir = if exe_dir.join("portable.txt").is_file() {
            exe_dir
        } else {
            default_data_dir()?
        };
        fs::create_dir_all(&data_dir).map_err(|error| {
            format!(
                "Не создаётся папка данных {}: {error}",
                data_dir.display()
            )
        })?;
        Ok(Self { data_dir })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn pets_dir(&self) -> PathBuf {
        self.data_dir.join("pets")
    }

    pub fn config_path(&self) -> PathBuf {
        self.data_dir.join("config.json")
    }

    pub fn phrases_path(&self) -> PathBuf {
        self.data_dir.join("phrases.txt")
    }
}

#[cfg(windows)]
fn default_data_dir() -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .ok_or_else(|| "Не удалось определить %APPDATA%".to_string())?;
    Ok(appdata.join(APP_NAME))
}

#[cfg(target_os = "macos")]
fn default_data_dir() -> Result<PathBuf, String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "Не удалось определить $HOME".to_string())?;
    Ok(home.join("Library").join("Application Support").join(APP_NAME))
}
