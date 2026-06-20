mod theme;
mod icon;
mod meta;
mod git;
mod hex;
mod interactive;
mod config;
mod highlight;

use clap::Parser;
use std::path::PathBuf;
use std::fs::File;
use std::io::{self, BufReader, IsTerminal, Read};
use memmap2::MmapOptions;

#[derive(Parser)]
#[command(
    author, version,
    about  = "rat — a majestic text viewer. cat < bat < rat.",
    long_about = None
)]
struct Cli {
    /// File to view (omit to read from stdin)
    file: Option<PathBuf>,

    /// Language for syntax highlighting (e.g. rs, py, json)
    #[arg(short, long)]
    language: Option<String>,

    /// Launch interactive TUI mode (scroll, search, edit)
    #[arg(short, long)]
    interactive: bool,
}

fn main() {
    let cli = Cli::parse();
    let cfg = config::load_config();
    let is_interactive = cli.interactive || cfg.interactive;

    match cli.file {
        // ── File mode ──────────────────────────────────────────────────────────
        Some(ref path) => {
            if !path.exists() {
                eprintln!("rat: {}: No such file or directory", path.display());
                std::process::exit(1);
            }

            if path.is_dir() {
                eprintln!("rat: {}: Is a directory", path.display());
                std::process::exit(1);
            }

            // Peek for binary content
            let mut peek_buf = vec![0u8; 8000];
            {
                let mut f = File::open(path).unwrap();
                let n = f.read(&mut peek_buf).unwrap_or(0);
                peek_buf.truncate(n);
            }

            if hex::is_binary(&peek_buf) {
                // Binary → hex view
                let f = File::open(path).unwrap();
                let filename = path.file_name().unwrap_or_default().to_string_lossy();
                hex::render_hex(BufReader::new(f), &filename);
                return;
            }

            let file = File::open(path).unwrap();
            let mmap = unsafe { MmapOptions::new().map(&file).unwrap() };
            let content_str = std::str::from_utf8(&mmap).unwrap_or("");

            if is_interactive {
                // Interactive TUI mode uses zero-copy references where possible
                let lines: Vec<String> = content_str.lines().map(|l| l.to_string()).collect(); // We still allocate lines for editing, but mapping is instant
                interactive::run(Some(path), cli.language, lines, &cfg);
            } else {
                // Normal paged output
                if io::stdout().is_terminal() {
                    pager::Pager::with_pager("less -R").setup();
                }
                theme::render_str(Some(path), cli.language, content_str, &cfg);
            }
        }

        // ── Stdin mode ─────────────────────────────────────────────────────────
        None => {
            if io::stdin().is_terminal() {
                eprintln!("rat: no file given and no stdin piped. Try `rat --help`.");
                std::process::exit(1);
            }

            if is_interactive {
                let mut content = String::new();
                io::stdin().lock().read_to_string(&mut content).unwrap();
                let lines: Vec<String> = content.lines().map(|l| l.to_string()).collect();
                interactive::run(None, cli.language, lines, &cfg);
            } else {
                let stdin = io::stdin();
                theme::render_stream(None, cli.language, stdin.lock(), &cfg);
            }
        }
    }
}
