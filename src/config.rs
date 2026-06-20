use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use crossterm::style::Color;

#[derive(Serialize, Deserialize, Debug)]
pub struct Config {
    pub theme: String,
    pub interactive: bool,
    pub gradient_start: String,
    pub gradient_end: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "base16-ocean.dark".to_string(),
            interactive: false,
            gradient_start: "#5EEAD4".to_string(), // Teal
            gradient_end: "#A78BFA".to_string(),   // Violet
        }
    }
}

pub fn load_config() -> Config {
    if let Some(proj_dirs) = ProjectDirs::from("com", "rat", "rat") {
        let config_dir = proj_dirs.config_dir();
        let config_file = config_dir.join("rat.toml");

        if config_file.exists() {
            if let Ok(contents) = fs::read_to_string(config_file) {
                if let Ok(config) = toml::from_str(&contents) {
                    return config;
                }
            }
        }
    }
    Config::default()
}

pub fn parse_color(hex: &str) -> Color {
    let hex = hex.trim_start_matches('#');
    if hex.len() == 6 {
        if let Ok(r) = u8::from_str_radix(&hex[0..2], 16) {
            if let Ok(g) = u8::from_str_radix(&hex[2..4], 16) {
                if let Ok(b) = u8::from_str_radix(&hex[4..6], 16) {
                    return Color::Rgb { r, g, b };
                }
            }
        }
    }
    // Fallback to Teal
    Color::Rgb { r: 94, g: 234, b: 212 }
}
