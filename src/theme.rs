use syntect::easy::HighlightLines;
use syntect::highlighting::Style;
use syntect::util::as_24_bit_terminal_escaped;
use crossterm::style::{Color, SetForegroundColor, ResetColor};
use crossterm::{queue, ExecutableCommand};
use std::path::Path;
use std::io::{stdout, BufRead, Write, BufWriter};

use crate::icon;
use crate::meta;
use crate::git::{get_git_status, GitLineStatus};
use crate::config;
use crate::highlight;

// ─── Color Helpers ─────────────────────────────────────────────────────────────

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let (r1, g1, b1) = match a { Color::Rgb { r, g, b } => (r, g, b), _ => (0,0,0) };
    let (r2, g2, b2) = match b { Color::Rgb { r, g, b } => (r, g, b), _ => (0,0,0) };
    Color::Rgb {
        r: (r1 as f32 + (r2 as f32 - r1 as f32) * t) as u8,
        g: (g1 as f32 + (g2 as f32 - g1 as f32) * t) as u8,
        b: (b1 as f32 + (b2 as f32 - b1 as f32) * t) as u8,
    }
}

// ─── Render ────────────────────────────────────────────────────────────────────

pub fn render_stream<R: BufRead>(path: Option<&Path>, manual_lang: Option<String>, reader: R, cfg: &config::Config) {
    let content = reader.lines().filter_map(Result::ok).collect::<Vec<_>>().join("\n");
    render_str(path, manual_lang, &content, cfg);
}

pub fn render_str(path: Option<&Path>, manual_lang: Option<String>, content: &str, cfg: &config::Config) {
    let stdout = stdout();
    let mut out = BufWriter::with_capacity(64 * 1024, stdout.lock());

    let filename = path
        .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
        .unwrap_or_else(|| "stdin".to_string());

    let ext = manual_lang
        .or_else(|| path.and_then(|p| p.extension().map(|e| e.to_string_lossy().to_string())))
        .unwrap_or_else(|| "txt".to_string());

    // ── Syntax ──────────────────────────────────────────────────────────────────
    let ps = highlight::get_syntax_set();
    let ts = highlight::get_theme_set();
    let syntax = ps
        .find_syntax_by_extension(&ext)
        .or_else(|| ps.find_syntax_by_name(&ext))
        .unwrap_or_else(|| ps.find_syntax_plain_text());
    
    let theme_name = if ts.themes.contains_key(&cfg.theme) { &cfg.theme } else { "base16-ocean.dark" };
    let theme = &ts.themes[theme_name];
    let mut highlighter = HighlightLines::new(syntax, theme);

    // ── Metadata ─────────────────────────────────────────────────────────────────
    let icon_info = icon::get_icon(&ext);
    let right = path.map(|p| format!(" {} ", meta::get_metadata_string(p))).unwrap_or_default();
    let git_status = path.map(|p| get_git_status(p)).unwrap_or_default();

    // ── Colors ───────────────────────────────────────────────────────────────────
    let c_border_top  = config::parse_color(&cfg.gradient_start);
    let c_border_bot  = config::parse_color(&cfg.gradient_end);
    let c_dim         = Color::Rgb { r:  55, g:  65, b:  81 }; // very dim gray (gutter separator)
    let c_linenum     = Color::Rgb { r:  75, g:  85, b:  99 }; // dim slate
    let c_linenum_hi  = Color::Rgb { r: 148, g: 163, b: 184 }; // brighter slate (every 10th)

    const C_GIT_ADD : Color = Color::Rgb { r:  74, g: 222, b: 128 }; // emerald-400
    const C_GIT_MOD : Color = Color::Rgb { r: 251, g: 191, b:  36 }; // amber-400
    const C_GIT_DEL : Color = Color::Rgb { r: 248, g: 113, b: 113 }; // red-400
    const C_STATUS_FG : Color = Color::Rgb { r: 148, g: 163, b: 184 };

    // ── Layout ───────────────────────────────────────────────────────────────────
    let term_width = crossterm::terminal::size().map(|(w, _)| w as usize).unwrap_or(100);

    // ── Header ───────────────────────────────────────────────────────────────────
    let label = format!("  {} {} ", icon_info.icon, filename);
    let label_vis = label.chars().count();
    let right_vis = right.chars().count();
    let fill = term_width.saturating_sub(4 + label_vis + right_vis);

    queue!(out, SetForegroundColor(c_border_top)).unwrap();
    write!(out, "╭─").unwrap();
    queue!(out, SetForegroundColor(icon_info.color)).unwrap();
    write!(out, "{}", label).unwrap();
    queue!(out, SetForegroundColor(c_border_top)).unwrap();
    for _ in 0..fill { write!(out, "─").unwrap(); }
    queue!(out, SetForegroundColor(C_STATUS_FG)).unwrap();
    write!(out, "{}", right).unwrap();
    queue!(out, SetForegroundColor(c_border_top)).unwrap();
    writeln!(out, "─╮").unwrap();

    // ── Lines ────────────────────────────────────────────────────────────────────
    let mut line_num = 1;

    for line in content.lines() {
        let l = format!("{}\n", line);

        // Syntax
        let ranges: Vec<(Style, &str)> = highlighter.highlight_line(&l, &ps).unwrap_or_default();
        let escaped = as_24_bit_terminal_escaped(&ranges[..], false);

        // Interpolate colors based on file progress
        let t = ((line_num % 1000) as f32) / 1000.0;
        let border_c = lerp(c_border_top, c_border_bot, t);
        let gutter_c = lerp(c_dim, Color::Rgb { r: 75, g: 55, b: 110 }, t);

        // Left border
        queue!(out, SetForegroundColor(border_c)).unwrap();
        write!(out, "│ ").unwrap();

        // Git status
        match git_status.get(&line_num) {
            Some(GitLineStatus::Added)    => { queue!(out, SetForegroundColor(C_GIT_ADD)).unwrap(); write!(out, "▎").unwrap(); }
            Some(GitLineStatus::Modified) => { queue!(out, SetForegroundColor(C_GIT_MOD)).unwrap(); write!(out, "▎").unwrap(); }
            Some(GitLineStatus::Deleted)  => { queue!(out, SetForegroundColor(C_GIT_DEL)).unwrap(); write!(out, "▎").unwrap(); }
            None                          => { queue!(out, SetForegroundColor(c_dim)).unwrap();     write!(out, " ").unwrap(); }
        }

        // Line number
        write!(out, " ").unwrap();
        let num_c = if line_num % 10 == 0 { c_linenum_hi } else { c_linenum };
        queue!(out, SetForegroundColor(num_c)).unwrap();
        write!(out, "{:>4}", line_num).unwrap();

        // Gutter separator
        queue!(out, SetForegroundColor(gutter_c)).unwrap();
        write!(out, " ▏ ").unwrap();

        // Code
        queue!(out, ResetColor).unwrap();
        write!(out, "{}", escaped).unwrap();

        line_num += 1;
    }

    // ── Footer ───────────────────────────────────────────────────────────────────
    queue!(out, SetForegroundColor(c_border_bot)).unwrap();
    write!(out, "╰").unwrap();
    for _ in 0..term_width.saturating_sub(2) { write!(out, "─").unwrap(); }
    writeln!(out, "╯").unwrap();
    queue!(out, ResetColor).unwrap();
    out.flush().unwrap();
}
