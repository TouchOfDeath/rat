use syntect::easy::HighlightLines;
use syntect::parsing::SyntaxSet;
use syntect::highlighting::{ThemeSet, Style};
use syntect::util::as_24_bit_terminal_escaped;
use crossterm::style::{Color, SetForegroundColor, ResetColor};
use crossterm::ExecutableCommand;
use std::io::{stdout, BufRead};
use std::path::Path;
use std::fs;

use crate::icon;
use crate::meta;
use crate::git::{get_git_status, GitLineStatus};

fn interpolate_color(start: Color, end: Color, fraction: f32) -> Color {
    let fraction = fraction.clamp(0.0, 1.0);
    let (r1, g1, b1) = match start { Color::Rgb {r, g, b} => (r, g, b), _ => (0, 255, 255) };
    let (r2, g2, b2) = match end { Color::Rgb {r, g, b} => (r, g, b), _ => (180, 136, 255) };
    
    let r = (r1 as f32 + (r2 as f32 - r1 as f32) * fraction) as u8;
    let g = (g1 as f32 + (g2 as f32 - g1 as f32) * fraction) as u8;
    let b = (b1 as f32 + (b2 as f32 - b1 as f32) * fraction) as u8;
    
    Color::Rgb { r, g, b }
}

pub fn render<R: BufRead>(path: &Path, reader: R) {
    let mut out = stdout();
    let filename = path.file_name().unwrap_or_default().to_string_lossy();
    let ext = path.extension().unwrap_or_default().to_string_lossy();

    let ps = SyntaxSet::load_defaults_newlines();
    let ts = ThemeSet::load_defaults();
    let syntax = ps.find_syntax_by_extension(&ext).unwrap_or_else(|| ps.find_syntax_plain_text());
    let theme = &ts.themes["base16-ocean.dark"];
    let mut highlighter = HighlightLines::new(syntax, theme);

    let icon_info = icon::get_icon(&ext);
    let metadata_str = meta::get_metadata_string(path);
    let git_status = get_git_status(path);

    let border_start = Color::Rgb { r: 0, g: 255, b: 255 }; // Cyan
    let border_end = Color::Rgb { r: 180, g: 136, b: 255 }; // Purple

    // Header
    out.execute(SetForegroundColor(border_start)).unwrap();
    print!("╭─── ");
    out.execute(SetForegroundColor(icon_info.color)).unwrap();
    print!("{} ", icon_info.icon);
    out.execute(SetForegroundColor(border_start)).unwrap();
    
    let left_side = format!(" {} ─", filename);
    print!("{}", left_side);
    
    let right_side = format!(" {} ─╮", metadata_str);
    let fill_len = 80_usize.saturating_sub(6 + 2 + left_side.chars().count() + right_side.chars().count());
    for _ in 0..fill_len {
        print!("─");
    }
    println!("{}", right_side);
    
    let estimated_lines = std::cmp::max(1, fs::metadata(path).map(|m| m.len()).unwrap_or(1000) / 30) as f32;
    let mut line_num = 1;

    for line in reader.lines() {
        if let Ok(line) = line {
            let line_with_nl = format!("{}\n", line);
            let ranges: Vec<(Style, &str)> = highlighter.highlight_line(&line_with_nl, &ps).unwrap();
            let escaped = as_24_bit_terminal_escaped(&ranges[..], true);
            
            let fraction = (line_num as f32) / estimated_lines;
            let current_border_color = interpolate_color(border_start, border_end, fraction);
            
            // Border
            out.execute(SetForegroundColor(current_border_color)).unwrap();
            print!("│ ");
            
            // Git Gutter
            match git_status.get(&line_num) {
                Some(GitLineStatus::Added) => {
                    out.execute(SetForegroundColor(Color::Rgb { r: 46, g: 160, b: 67 })).unwrap();
                    print!("+ ");
                },
                Some(GitLineStatus::Modified) => {
                    out.execute(SetForegroundColor(Color::Rgb { r: 210, g: 153, b: 34 })).unwrap();
                    print!("~ ");
                },
                Some(GitLineStatus::Deleted) => {
                    out.execute(SetForegroundColor(Color::Rgb { r: 248, g: 81, b: 73 })).unwrap();
                    print!("- ");
                },
                None => {
                    print!("  ");
                }
            }

            // Line Number (Brighten every 10th line)
            if line_num % 10 == 0 {
                out.execute(SetForegroundColor(Color::Rgb { r: 150, g: 150, b: 150 })).unwrap();
            } else {
                out.execute(SetForegroundColor(Color::Rgb { r: 80, g: 80, b: 80 })).unwrap();
            }
            print!("{:>4} │ ", line_num);
            
            out.execute(ResetColor).unwrap();
            
            print!("{}", escaped);
            
            line_num += 1;
        }
    }
    
    out.execute(SetForegroundColor(border_end)).unwrap();
    print!("╰");
    for _ in 0..78 {
        print!("─");
    }
    println!("╯");
    out.execute(ResetColor).unwrap();
}
