/// Interactive TUI mode for rat.
///
/// Keys:
///   ↑ / k          scroll up
///   ↓ / j          scroll down
///   PgUp / Ctrl-U  scroll half page up
///   PgDn / Ctrl-D  scroll half page down
///   g              go to top
///   G              go to bottom
///   /              enter search mode (type pattern + Enter)
///   n              next search result
///   N              previous search result
///   e              open file in $EDITOR at current line
///   q / Esc        quit
use std::io::{stdout, Write};
use std::path::Path;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    execute,
    style::{Color, SetForegroundColor, ResetColor},
    terminal::{self, ClearType},
    ExecutableCommand,
};
use syntect::easy::HighlightLines;
use syntect::highlighting::Style;
use syntect::util::as_24_bit_terminal_escaped;

use crate::icon;
use crate::git::{get_git_status, GitLineStatus};
use crate::config;
use crate::highlight;

// ─── Color palette (same as theme.rs) ─────────────────────────────────────────
const C_DIM        : Color = Color::Rgb { r:  55, g:  65, b:  81 };
const C_LINENUM    : Color = Color::Rgb { r:  75, g:  85, b:  99 };
const C_LINENUM_HI : Color = Color::Rgb { r: 148, g: 163, b: 184 };
const C_GIT_ADD    : Color = Color::Rgb { r:  74, g: 222, b: 128 };
const C_GIT_MOD    : Color = Color::Rgb { r: 251, g: 191, b:  36 };
const C_GIT_DEL    : Color = Color::Rgb { r: 248, g: 113, b: 113 };
const C_SEARCH_HL  : Color = Color::Rgb { r: 255, g: 213, b:   0 };
#[allow(dead_code)]
const C_STATUS_BG  : Color = Color::Rgb { r:  30, g:  41, b:  59 };
const C_STATUS_FG  : Color = Color::Rgb { r: 148, g: 163, b: 184 };
const C_CMD_FG     : Color = Color::Rgb { r: 167, g: 139, b: 250 };
const C_MATCH_FG   : Color = Color::Rgb { r:  30, g:  41, b:  59 };

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let (r1, g1, b1) = match a { Color::Rgb { r, g, b } => (r, g, b), _ => (0,0,0) };
    let (r2, g2, b2) = match b { Color::Rgb { r, g, b } => (r, g, b), _ => (0,0,0) };
    Color::Rgb {
        r: (r1 as f32 + (r2 as f32 - r1 as f32) * t) as u8,
        g: (g1 as f32 + (g2 as f32 - g1 as f32) * t) as u8,
        b: (b1 as f32 + (b2 as f32 - b1 as f32) * t) as u8,
    }
}

// ─── State ─────────────────────────────────────────────────────────────────────

#[derive(PartialEq)]
enum Mode { Normal, Search }

struct State {
    lines      : Vec<String>,
    offset     : usize,   // first visible line (0-indexed)
    mode       : Mode,
    query      : String,
    matches    : Vec<usize>, // line indices that match (0-indexed)
    match_idx  : usize,      // cursor into `matches`
    path       : Option<std::path::PathBuf>,
}

impl State {
    fn run_search(&mut self) {
        let q = self.query.to_lowercase();
        self.matches = self.lines.iter().enumerate()
            .filter(|(_, l)| l.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        self.match_idx = 0;
        if let Some(&first) = self.matches.first() {
            self.offset = first;
        }
    }

    fn next_match(&mut self, term_h: usize) {
        if self.matches.is_empty() { return; }
        self.match_idx = (self.match_idx + 1) % self.matches.len();
        let target = self.matches[self.match_idx];
        self.scroll_to(target, term_h);
    }

    fn prev_match(&mut self, term_h: usize) {
        if self.matches.is_empty() { return; }
        if self.match_idx == 0 { self.match_idx = self.matches.len() - 1; }
        else { self.match_idx -= 1; }
        let target = self.matches[self.match_idx];
        self.scroll_to(target, term_h);
    }

    fn scroll_to(&mut self, target: usize, term_h: usize) {
        let viewport = term_h.saturating_sub(3); // header + footer
        // center the match in the viewport
        self.offset = target.saturating_sub(viewport / 2);
    }

    fn clamp_offset(&mut self, term_h: usize) {
        let viewport = term_h.saturating_sub(3);
        let max_off = self.lines.len().saturating_sub(viewport);
        self.offset = self.offset.min(max_off);
    }
}

// ─── Drawing ───────────────────────────────────────────────────────────────────

fn draw(
    state    : &State,
    cfg      : &config::Config,
    hl_cache : &mut Vec<String>, // pre-highlighted lines (ANSI escaped)
    git_st   : &std::collections::HashMap<usize, GitLineStatus>,
    icon_c   : Color,
    icon_ch  : &str,
    filename : &str,
    _ext     : &str,
) {
    let mut out = stdout();
    let (term_w, term_h) = terminal::size().unwrap_or((100, 40));
    let term_w = term_w as usize;
    let term_h = term_h as usize;
    let viewport = term_h.saturating_sub(3); // 1 header + 1 footer + 1 status bar
    let gutter   = 12_usize;
    let code_w   = term_w.saturating_sub(gutter + 3);

    execute!(out, terminal::Clear(ClearType::All), cursor::MoveTo(0, 0)).unwrap();

    // ── Header ────────────────────────────────────────────────────────────────
    let c_border_top = config::parse_color(&cfg.gradient_start);
    let c_border_bot = config::parse_color(&cfg.gradient_end);

    let total    = state.lines.len();
    let line_end = (state.offset + viewport).min(total);
    let pct      = if total == 0 { 0 } else { (state.offset * 100) / total.max(1) };

    let label    = format!("  {} {} ", icon_ch, filename);
    let right    = if state.mode == Mode::Search && !state.query.is_empty() {
        format!(" 🔍 \"{}\"  {} matches  {}%  ", state.query, state.matches.len(), pct)
    } else {
        format!(" {}–{} of {}  {}%  ", state.offset + 1, line_end, total, pct)
    };

    let label_vis = 2 + 2 + filename.chars().count() + 1;
    let right_vis = right.chars().count() + 2;
    let fill      = term_w.saturating_sub(4 + label_vis + right_vis);

    out.execute(SetForegroundColor(c_border_top)).unwrap();
    print!("╭─");
    out.execute(SetForegroundColor(icon_c)).unwrap();
    print!("{}", label);
    out.execute(SetForegroundColor(c_border_top)).unwrap();
    for _ in 0..fill { print!("─"); }
    out.execute(SetForegroundColor(C_STATUS_FG)).unwrap();
    print!("{}", right);
    out.execute(SetForegroundColor(c_border_top)).unwrap();
    println!("─╮");

    // ── Body lines ────────────────────────────────────────────────────────────
    let visible_lines = &state.lines[state.offset..line_end];

    for (v_idx, line) in visible_lines.iter().enumerate() {
        let abs_line = state.offset + v_idx; // 0-indexed
        let line_num = abs_line + 1;          // 1-indexed for display
        let t = (abs_line as f32 / total.max(1) as f32).clamp(0.0, 1.0);
        let border_c = lerp(c_border_top, c_border_bot, t);
        let gutter_c = lerp(C_DIM, Color::Rgb { r: 75, g: 55, b: 110 }, t);

        // Is this line a search match?
        let is_match = !state.query.is_empty()
            && line.to_lowercase().contains(&state.query.to_lowercase());
        let is_current_match = state.matches.get(state.match_idx).copied() == Some(abs_line);

        // Get or build highlighted version
        let escaped = if abs_line < hl_cache.len() {
            hl_cache[abs_line].clone()
        } else {
            String::new()
        };

        // Left border
        out.execute(SetForegroundColor(border_c)).unwrap();
        print!("│ ");

        // Git gutter
        match git_st.get(&line_num) {
            Some(GitLineStatus::Added)    => { out.execute(SetForegroundColor(C_GIT_ADD)).unwrap(); print!("▎"); }
            Some(GitLineStatus::Modified) => { out.execute(SetForegroundColor(C_GIT_MOD)).unwrap(); print!("▎"); }
            Some(GitLineStatus::Deleted)  => { out.execute(SetForegroundColor(C_GIT_DEL)).unwrap(); print!("▎"); }
            None                          => { out.execute(SetForegroundColor(C_DIM)).unwrap();     print!(" "); }
        }

        // Line number
        print!(" ");
        let num_c = if line_num % 10 == 0 { C_LINENUM_HI } else { C_LINENUM };
        out.execute(SetForegroundColor(num_c)).unwrap();
        print!("{:>4}", line_num);

        // Gutter separator
        out.execute(SetForegroundColor(gutter_c)).unwrap();
        print!(" ▏ ");

        // Code (truncate to code_w chars for viewport)
        out.execute(ResetColor).unwrap();

        let display_text: String = line.chars().take(code_w).collect();
        let visible_len = display_text.chars().count();

        if is_current_match {
            // Bright gold background highlight for the current match line
            out.execute(SetForegroundColor(C_SEARCH_HL)).unwrap();
            // Print with inline search term highlighted
            print_with_highlight(&mut out, &display_text, &state.query, C_SEARCH_HL, C_MATCH_FG, true);
        } else if is_match {
            // Dimmer gold for other match lines
            print_with_highlight(&mut out, &display_text, &state.query,
                Color::Rgb { r: 180, g: 140, b: 0 }, C_MATCH_FG, false);
        } else {
            print!("{}", escaped.chars().take(code_w * 10).collect::<String>()); // allow for ANSI overhead
        }

        // Padding
        let pad = code_w.saturating_sub(visible_len);
        print!("{:pad$}", "", pad = pad);
        
        // Minimap / Scrollbar
        let map_idx = v_idx;
        let track_char = if map_idx >= (state.offset * viewport) / total.max(1) 
            && map_idx < ((state.offset + viewport) * viewport) / total.max(1) {
            "█" // Thumb
        } else {
            "│" // Track
        };

        // Color based on git status in this region
        let map_line = (map_idx * total) / viewport.max(1);
        let mut map_color = border_c;
        if let Some(status) = git_st.get(&(map_line + 1)) {
            match status {
                GitLineStatus::Added => map_color = C_GIT_ADD,
                GitLineStatus::Modified => map_color = C_GIT_MOD,
                GitLineStatus::Deleted => map_color = C_GIT_DEL,
            }
        }
        
        out.execute(SetForegroundColor(map_color)).unwrap();
        println!(" {}", track_char);
    }

    // Fill any remaining viewport lines
    let rendered = visible_lines.len();
    for i in rendered..viewport {
        out.execute(SetForegroundColor(c_border_bot)).unwrap();
        print!("│");
        out.execute(SetForegroundColor(C_DIM)).unwrap();
        print!("{:w$}", "", w = term_w.saturating_sub(2));
        
        let track_char = if i >= (state.offset * viewport) / total.max(1) 
            && i < ((state.offset + viewport) * viewport) / total.max(1) {
            "█"
        } else {
            "│"
        };
        out.execute(SetForegroundColor(c_border_bot)).unwrap();
        println!(" {}", track_char);
    }

    // ── Status / command bar ──────────────────────────────────────────────────
    out.execute(SetForegroundColor(c_border_bot)).unwrap();
    print!("╰");
    let keys_str = if state.mode == Mode::Search {
        format!("  /{}", state.query)
    } else {
        "  q:quit  ↑↓/jk:scroll  /:search  n/N:next/prev  e:edit  g/G:top/bot  ".to_string()
    };
    out.execute(SetForegroundColor(C_CMD_FG)).unwrap();
    let keys_vis = keys_str.chars().count();
    print!("{}", keys_str);
    out.execute(SetForegroundColor(c_border_bot)).unwrap();
    let fill2 = term_w.saturating_sub(2 + keys_vis);
    for _ in 0..fill2 { print!("─"); }
    println!("╯");

    out.flush().unwrap();
}

fn print_with_highlight(
    out         : &mut impl Write,
    text        : &str,
    query       : &str,
    hl_fg       : Color,
    match_fg    : Color,
    is_current  : bool,
) {
    if query.is_empty() { print!("{}", text); return; }
    let text_lo = text.to_lowercase();
    let q_lo    = query.to_lowercase();
    let mut pos = 0;
    while pos < text.len() {
        if let Some(idx) = text_lo[pos..].find(&q_lo) {
            let before = &text[pos..pos + idx];
            let matched = &text[pos + idx..pos + idx + query.len()];
            // Non-match segment
            out.execute(SetForegroundColor(hl_fg)).unwrap();
            print!("{}", before);
            // Match segment
            if is_current {
                // use execute! macro style
                out.execute(crossterm::style::SetBackgroundColor(hl_fg)).unwrap();
                out.execute(SetForegroundColor(match_fg)).unwrap();
            } else {
                out.execute(SetForegroundColor(match_fg)).unwrap();
                out.execute(crossterm::style::SetBackgroundColor(
                    Color::Rgb { r: 160, g: 120, b: 0 })).unwrap();
            }
            print!("{}", matched);
            out.execute(crossterm::style::SetBackgroundColor(Color::Reset)).unwrap();
            pos += idx + query.len();
        } else {
            out.execute(SetForegroundColor(hl_fg)).unwrap();
            print!("{}", &text[pos..]);
            break;
        }
    }
    out.execute(ResetColor).unwrap();
}

// ─── Pre-highlight all lines ────────────────────────────────────────────────────

fn build_highlight_cache(lines: &[String], ext: &str, cfg: &config::Config) -> Vec<String> {
    let ps = highlight::get_syntax_set();
    let ts = highlight::get_theme_set();
    let syntax = ps.find_syntax_by_extension(ext)
        .or_else(|| ps.find_syntax_by_name(ext))
        .unwrap_or_else(|| ps.find_syntax_plain_text());
    let theme_name = if ts.themes.contains_key(&cfg.theme) { &cfg.theme } else { "base16-ocean.dark" };
    let theme = &ts.themes[theme_name];
    let mut hl = HighlightLines::new(syntax, theme);
    let mut cache = Vec::with_capacity(lines.len());
    for line in lines {
        let l = format!("{}\n", line);
        let ranges: Vec<(Style, &str)> = hl.highlight_line(&l, ps).unwrap_or_default();
        let trimmed: Vec<(Style, &str)> = ranges.iter()
            .map(|(s, t)| (*s, t.trim_end_matches('\n')))
            .collect();
        cache.push(as_24_bit_terminal_escaped(&trimmed, false));
    }
    cache
}

// ─── Entry point ───────────────────────────────────────────────────────────────

pub fn run(path: Option<&Path>, manual_lang: Option<String>, lines: Vec<String>, cfg: &config::Config) {
    let _ext = manual_lang
        .or_else(|| path.and_then(|p| p.extension().map(|e| e.to_string_lossy().to_string())))
        .unwrap_or_else(|| "txt".to_string());

    let filename = path
        .map(|p| p.file_name().unwrap_or_default().to_string_lossy().to_string())
        .unwrap_or_else(|| "stdin".to_string());

    let icon_info = icon::get_icon(&_ext);
    let git_st = path.map(|p| get_git_status(p)).unwrap_or_default();

    let mut hl_cache = build_highlight_cache(&lines, &_ext, cfg);
    // Ensure cache length matches lines
    while hl_cache.len() < lines.len() { hl_cache.push(String::new()); }

    let mut state = State {
        lines,
        offset   : 0,
        mode     : Mode::Normal,
        query    : String::new(),
        matches  : vec![],
        match_idx: 0,
        path     : path.map(|p| p.to_path_buf()),
    };

    // Enter alternate screen + raw mode
    terminal::enable_raw_mode().unwrap();
    execute!(stdout(), terminal::EnterAlternateScreen, cursor::Hide).unwrap();

    loop {
        let (_, term_h) = terminal::size().unwrap_or((100, 40));
        let term_h = term_h as usize;
        let viewport = term_h.saturating_sub(3);
        state.clamp_offset(term_h);

        draw(&state, cfg, &mut hl_cache, &git_st,
             icon_info.color, icon_info.icon, &filename, &_ext);

        // ── Input ─────────────────────────────────────────────────────────────
        if let Ok(ev) = event::read() {
            match state.mode {
                Mode::Normal => match ev {
                    Event::Key(KeyEvent { code: KeyCode::Char('q'), .. })
                    | Event::Key(KeyEvent { code: KeyCode::Esc, .. }) => break,

                    Event::Key(KeyEvent { code: KeyCode::Down, .. })
                    | Event::Key(KeyEvent { code: KeyCode::Char('j'), .. }) => {
                        state.offset = state.offset.saturating_add(1);
                    }

                    Event::Key(KeyEvent { code: KeyCode::Up, .. })
                    | Event::Key(KeyEvent { code: KeyCode::Char('k'), .. }) => {
                        state.offset = state.offset.saturating_sub(1);
                    }

                    Event::Key(KeyEvent { code: KeyCode::PageDown, .. })
                    | Event::Key(KeyEvent { code: KeyCode::Char('d'), modifiers: KeyModifiers::CONTROL, .. }) => {
                        state.offset = state.offset.saturating_add(viewport / 2);
                    }

                    Event::Key(KeyEvent { code: KeyCode::PageUp, .. })
                    | Event::Key(KeyEvent { code: KeyCode::Char('u'), modifiers: KeyModifiers::CONTROL, .. }) => {
                        state.offset = state.offset.saturating_sub(viewport / 2);
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('g'), .. }) => {
                        state.offset = 0;
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('G'), .. }) => {
                        state.offset = state.lines.len().saturating_sub(viewport);
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('/'), .. }) => {
                        state.mode  = Mode::Search;
                        state.query = String::new();
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('n'), .. }) => {
                        state.next_match(term_h);
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('N'), .. }) => {
                        state.prev_match(term_h);
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char('e'), .. }) => {
                        if let Some(ref p) = state.path {
                            // Exit raw mode, open editor, come back
                            terminal::disable_raw_mode().unwrap();
                            execute!(stdout(), terminal::LeaveAlternateScreen, cursor::Show).unwrap();
                            let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string());
                            let line_arg = format!("+{}", state.offset + 1);
                            std::process::Command::new(&editor)
                                .arg(&line_arg)
                                .arg(p)
                                .status()
                                .ok();
                            // Reload the file
                            if let Ok(content) = std::fs::read_to_string(p) {
                                state.lines = content.lines().map(|l| l.to_string()).collect();
                                hl_cache = build_highlight_cache(&state.lines, &_ext, cfg);
                            }
                            terminal::enable_raw_mode().unwrap();
                            execute!(stdout(), terminal::EnterAlternateScreen, cursor::Hide).unwrap();
                        }
                    }

                    _ => {}
                },

                Mode::Search => match ev {
                    Event::Key(KeyEvent { code: KeyCode::Enter, .. }) => {
                        state.run_search();
                        state.mode = Mode::Normal;
                    }

                    Event::Key(KeyEvent { code: KeyCode::Esc, .. }) => {
                        state.mode  = Mode::Normal;
                        state.query = String::new();
                        state.matches.clear();
                    }

                    Event::Key(KeyEvent { code: KeyCode::Backspace, .. }) => {
                        state.query.pop();
                    }

                    Event::Key(KeyEvent { code: KeyCode::Char(c), .. }) => {
                        state.query.push(c);
                    }

                    _ => {}
                },
            }
        }
    }

    // Restore terminal
    terminal::disable_raw_mode().unwrap();
    execute!(stdout(), terminal::LeaveAlternateScreen, cursor::Show).unwrap();
}
