use crossterm::style::Color;

pub struct IconInfo {
    pub icon: &'static str,
    pub color: Color,
}

pub fn get_icon(ext: &str) -> IconInfo {
    match ext {
        "rs" => IconInfo { icon: "🦀", color: Color::Rgb { r: 222, g: 165, b: 132 } },
        "py" => IconInfo { icon: "", color: Color::Rgb { r: 53, g: 114, b: 165 } },
        "js" => IconInfo { icon: "", color: Color::Rgb { r: 241, g: 224, b: 90 } },
        "ts" => IconInfo { icon: "", color: Color::Rgb { r: 49, g: 120, b: 198 } },
        "go" => IconInfo { icon: "", color: Color::Rgb { r: 0, g: 173, b: 216 } },
        "cpp" | "cc" | "cxx" => IconInfo { icon: "", color: Color::Rgb { r: 243, g: 75, b: 125 } }, 
        "c" | "h" => IconInfo { icon: "", color: Color::Rgb { r: 85, g: 85, b: 85 } },
        "md" => IconInfo { icon: "", color: Color::Rgb { r: 255, g: 255, b: 255 } },
        "json" => IconInfo { icon: "", color: Color::Rgb { r: 203, g: 203, b: 203 } },
        "toml" | "yaml" | "yml" => IconInfo { icon: "", color: Color::Rgb { r: 153, g: 153, b: 153 } },
        "html" => IconInfo { icon: "", color: Color::Rgb { r: 227, g: 76, b: 38 } },
        "css" => IconInfo { icon: "", color: Color::Rgb { r: 86, g: 61, b: 124 } },
        "sh" | "bash" => IconInfo { icon: "", color: Color::Rgb { r: 137, g: 224, b: 81 } },
        _ => IconInfo { icon: "", color: Color::Rgb { r: 200, g: 200, b: 200 } },
    }
}

pub fn get_dir_icon() -> IconInfo {
    IconInfo {
        icon: "", // Folder icon
        color: Color::Rgb { r: 94, g: 234, b: 212 }, // Cyan/Teal
    }
}
