mod score;

use std::env;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Folder names to skip at any depth.
const SKIP: [&str; 3] = [".git", "node_modules", "Library"];

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let query = match args.as_slice() {
        [command, query] if command == "list" => query.to_lowercase(),
        _ => {
            eprintln!("usage: finder list <query>");
            std::process::exit(2);
        }
    };

    let home = match env::var_os("HOME") {
        Some(home) => PathBuf::from(home),
        None => {
            eprintln!("finder: HOME is not set");
            std::process::exit(1);
        }
    };

    let scan_start = Instant::now();
    let paths = scan(&home);
    let scan_time = scan_start.elapsed();
    let scanned = paths.len();

    let search_start = Instant::now();
    let mut results: Vec<(i32, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let points = score::score(&query, &searchable(&path, &home))?;
            Some((points, path))
        })
        .collect();

    // Best score first, then alphabetical.
    results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let search_time = search_start.elapsed();

    let mut out = BufWriter::new(io::stdout().lock());
    for (_, path) in &results {
        // stdout may close early, e.g. `finder | head`.
        if writeln!(out, "{}", path.display()).is_err() {
            break;
        }
    }
    drop(out); // flush before printing times

    eprintln!("scan:   {scan_time:.1?} ({scanned} paths)");
    eprintln!("search: {search_time:.1?} ({} matches)", results.len());
}

/// Lowercase path relative to `home`.
fn searchable(path: &Path, home: &Path) -> String {
    let below_home = path.strip_prefix(home).unwrap_or(path);
    below_home.to_string_lossy().to_lowercase()
}

/// Lists all files and folders under `root`, ignoring unreadable ones.
fn scan(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut to_visit = vec![root.to_path_buf()];

    while let Some(folder) = to_visit.pop() {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            // file_type() doesn't follow symlinks, which avoids loops.
            let is_folder = match entry.file_type() {
                Ok(kind) => kind.is_dir(),
                Err(_) => continue,
            };

            if is_folder && SKIP.iter().any(|name| entry.file_name() == *name) {
                continue;
            }

            let path = entry.path();
            if is_folder {
                to_visit.push(path.clone());
            }
            found.push(path);
        }
    }

    found
}
