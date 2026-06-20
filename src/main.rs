mod theme;
mod icon;
mod meta;
mod git;

use clap::Parser;
use std::path::PathBuf;
use std::fs::File;
use std::io::BufReader;

#[derive(Parser)]
#[command(author, version, about = "A majestic text viewer", long_about = None)]
struct Cli {
    /// The file to view
    file: PathBuf,
}

fn main() {
    let cli = Cli::parse();
    
    if !cli.file.exists() {
        eprintln!("Error: File not found");
        std::process::exit(1);
    }

    let file = File::open(&cli.file).unwrap();
    let reader = BufReader::new(file);

    theme::render(&cli.file, reader);
}
