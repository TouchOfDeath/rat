use std::process::Command;
use std::path::Path;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum GitLineStatus {
    Added,
    Modified,
    Deleted,
}

pub fn get_git_status(path: &Path) -> HashMap<usize, GitLineStatus> {
    let mut statuses = HashMap::new();
    
    if let Ok(output) = Command::new("git")
        .args(&["diff", "-U0"])
        .arg(path)
        .output() 
    {
        if !output.status.success() {
            return statuses;
        }
        
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            if line.starts_with("@@ ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() < 3 { continue; }
                
                let old_part = parts[1];
                let new_part = parts[2];
                
                let (new_start, new_count) = parse_hunk_part(new_part.trim_start_matches('+'));
                let (old_start, old_count) = parse_hunk_part(old_part.trim_start_matches('-'));
                
                if new_count == 0 {
                    let mark_line = if old_start == 0 { 1 } else { new_start };
                    statuses.insert(mark_line, GitLineStatus::Deleted);
                } else if old_count == 0 {
                    for i in 0..new_count {
                        statuses.insert(new_start + i, GitLineStatus::Added);
                    }
                } else {
                    for i in 0..new_count {
                        statuses.insert(new_start + i, GitLineStatus::Modified);
                    }
                }
            }
        }
    }
    
    statuses
}

fn parse_hunk_part(part: &str) -> (usize, usize) {
    if let Some((start_str, count_str)) = part.split_once(',') {
        let start = start_str.parse().unwrap_or(0);
        let count = count_str.parse().unwrap_or(1);
        (start, count)
    } else {
        (part.parse().unwrap_or(0), 1)
    }
}
