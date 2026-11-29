use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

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

impl Default for Config {
    fn default() -> Self {
        Self {
            pet: None,
            scale: 1.0,
            follow_cursor: true,
            animation_speed: 1.0,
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
        cfg.scale = cfg.scale.clamp(0.5, 1.5);
        cfg.animation_speed = cfg.animation_speed.clamp(0.5, 2.0);
        cfg
    }

    pub fn save(&self, path: &Path) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text);
        }
    }
}

#[derive(Clone)]
pub struct Paths {
    pub exe_dir: PathBuf,
}

impl Paths {
    pub fn new() -> Self {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from("."));
        Self { exe_dir }
    }

    pub fn pets_dir(&self) -> PathBuf {
        self.exe_dir.join("pets")
    }

    pub fn config_path(&self) -> PathBuf {
        self.exe_dir.join("config.json")
    }

    pub fn phrases_path(&self) -> PathBuf {
        self.exe_dir.join("phrases.txt")
    }
}
