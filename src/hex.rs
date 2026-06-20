use std::io::{stdout, Read};
use crossterm::style::{Color, SetForegroundColor, ResetColor};
use crossterm::ExecutableCommand;

const BYTES_PER_ROW: usize = 16;

pub fn is_binary(data: &[u8]) -> bool {
    let check_len = data.len().min(8000);
    data[..check_len].contains(&0)
}

pub fn render_hex<R: Read>(mut reader: R, filename: &str) {
    let mut out = stdout();
    let mut data = Vec::new();
    reader.read_to_end(&mut data).unwrap();

    let term_width = crossterm::terminal::size().map(|(w, _)| w as usize).unwrap_or(100);

    let c_top   = Color::Rgb { r: 94,  g: 234, b: 212 };
    let c_bot   = Color::Rgb { r: 167, g: 139, b: 250 };
    let c_addr  = Color::Rgb { r: 148, g: 163, b: 184 };
    let c_hex0  = Color::Rgb { r: 167, g: 139, b: 250 };
    let c_hex1  = Color::Rgb { r: 129, g: 140, b: 248 };
    let c_ascii = Color::Rgb { r: 94,  g: 234, b: 212 };
    let c_null  = Color::Rgb { r: 55,  g: 65,  b: 81  };
    let c_print = Color::Rgb { r: 226, g: 232, b: 240 };
    let c_meta  = Color::Rgb { r: 148, g: 163, b: 184 };

    // ── Header ──────────────────────────────────────────────────────────────────
    let size_str = format_size(data.len());
    let label    = format!("  \u{f12a}  {} ", filename); // nerd font binary icon
    let meta     = format!(" {} · {} bytes ", size_str, data.len());
    let fill     = term_width.saturating_sub(2 + label.chars().count() + meta.chars().count());

    out.execute(SetForegroundColor(c_top)).unwrap();
    print!("╭─");
    out.execute(SetForegroundColor(Color::Rgb { r: 251, g: 191, b: 36 })).unwrap();
    print!("{}", label);
    out.execute(SetForegroundColor(c_top)).unwrap();
    for _ in 0..fill { print!("─"); }
    out.execute(SetForegroundColor(c_meta)).unwrap();
    print!("{}", meta);
    out.execute(SetForegroundColor(c_top)).unwrap();
    println!("─╮");

    // ── Column header ────────────────────────────────────────────────────────────
    out.execute(SetForegroundColor(c_top)).unwrap();
    print!("│ ");
    out.execute(SetForegroundColor(c_addr)).unwrap();
    print!("  Offset  ");
    out.execute(SetForegroundColor(c_top)).unwrap();
    print!("▏ ");
    out.execute(SetForegroundColor(c_addr)).unwrap();
    print!("00 01 02 03 04 05 06 07  08 09 0A 0B 0C 0D 0E 0F");
    out.execute(SetForegroundColor(c_top)).unwrap();
    print!("  ▏ ");
    out.execute(SetForegroundColor(c_addr)).unwrap();
    print!("ASCII");
    // pad to right border
    let col_header_inner = 10 + 2 + 49 + 5 + 5;
    let pad = term_width.saturating_sub(4 + col_header_inner);
    print!("{:pad$}", "", pad = pad);
    out.execute(SetForegroundColor(c_top)).unwrap();
    println!(" │");

    // ── Data rows ────────────────────────────────────────────────────────────────
    let total_rows = (data.len() + BYTES_PER_ROW - 1) / BYTES_PER_ROW;
    for (row_idx, chunk) in data.chunks(BYTES_PER_ROW).enumerate() {
        let offset = row_idx * BYTES_PER_ROW;
        let t = (row_idx as f32 / total_rows.max(1) as f32).clamp(0.0, 1.0);

        let border_c = lerp(c_top, c_bot, t);
        out.execute(SetForegroundColor(border_c)).unwrap();
        print!("│ ");

        // Address
        out.execute(SetForegroundColor(c_addr)).unwrap();
        print!("{:08X}", offset);
        out.execute(SetForegroundColor(lerp(c_top, c_bot, t))).unwrap();
        print!("  ▏ ");

        // Hex bytes
        for (i, byte) in chunk.iter().enumerate() {
            if i == 8 { print!(" "); } // visual split at byte 8
            let hc = if i % 2 == 0 { c_hex0 } else { c_hex1 };
            if *byte == 0 {
                out.execute(SetForegroundColor(c_null)).unwrap();
            } else {
                out.execute(SetForegroundColor(hc)).unwrap();
            }
            print!("{:02X} ", byte);
        }
        // Pad if last row is short
        let missing = BYTES_PER_ROW - chunk.len();
        for i in 0..missing {
            if (chunk.len() + i) == 8 { print!(" "); }
            print!("   ");
        }

        let _ = out.execute(SetForegroundColor(border_c));
        print!("  ▏ ");

        // ASCII view
        for byte in chunk {
            if *byte == 0 {
                let _ = out.execute(SetForegroundColor(c_null));
                print!("·");
            } else if byte.is_ascii_graphic() {
                let _ = out.execute(SetForegroundColor(c_print));
                print!("{}", *byte as char);
            } else {
                let _ = out.execute(SetForegroundColor(c_ascii));
                print!("•");
            }
        }
        // Pad ASCII to full width
        for _ in 0..missing { print!(" "); }

        // Right border padding + border
        out.execute(SetForegroundColor(border_c)).unwrap();
        println!(" │");
    }

    // ── Footer ───────────────────────────────────────────────────────────────────
    let footer_label = format!("  {} bytes  ", data.len());
    let footer_fill  = term_width.saturating_sub(2 + footer_label.chars().count());
    out.execute(SetForegroundColor(c_bot)).unwrap();
    print!("╰");
    out.execute(SetForegroundColor(Color::Rgb { r: 100, g: 80, b: 160 })).unwrap();
    print!("{}", footer_label);
    out.execute(SetForegroundColor(c_bot)).unwrap();
    for _ in 0..footer_fill { print!("─"); }
    println!("╯");
    out.execute(ResetColor).unwrap();
}

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let (r1, g1, b1) = match a { Color::Rgb { r, g, b } => (r, g, b), _ => (255,255,255) };
    let (r2, g2, b2) = match b { Color::Rgb { r, g, b } => (r, g, b), _ => (255,255,255) };
    Color::Rgb {
        r: (r1 as f32 + (r2 as f32 - r1 as f32) * t) as u8,
        g: (g1 as f32 + (g2 as f32 - g1 as f32) * t) as u8,
        b: (b1 as f32 + (b2 as f32 - b1 as f32) * t) as u8,
    }
}

fn format_size(bytes: usize) -> String {
    if bytes < 1024 { format!("{} B", bytes) }
    else if bytes < 1024 * 1024 { format!("{:.1} KB", bytes as f64 / 1024.0) }
    else { format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0)) }
}
