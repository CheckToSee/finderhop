mod index;
mod score;

use std::env;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

/// Folder names to skip at any depth.
const SKIP: [&str; 3] = [".git", "node_modules", "Library"];

/// Where the index is saved, relative to the home folder.
const INDEX_FILE: &str = ".cache/finder/paths";

fn main() {
    let home = match env::var_os("HOME") {
        Some(home) => PathBuf::from(home),
        None => {
            eprintln!("finder: HOME is not set");
            std::process::exit(1);
        }
    };

    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [command] if command == "index" => {
            if let Err(error) = save_index(&timed_scan(&home), &home) {
                eprintln!("finder: can't save the index: {error}");
                std::process::exit(1);
            }
        }
        [command, query] if command == "list" => list(query, &home),
        [command, query] if command == "jump" => jump(query, &home),
        _ => {
            eprintln!("usage: finder list <query>");
            eprintln!("       finder jump <query>");
            eprintln!("       finder index");
            std::process::exit(2);
        }
    }
}

fn timed_scan(home: &Path) -> Vec<PathBuf> {
    let start = Instant::now();
    let paths = scan(home);
    eprintln!("scan:   {:.1?} ({} paths)", start.elapsed(), paths.len());
    paths
}

fn save_index(paths: &[PathBuf], home: &Path) -> io::Result<()> {
    index::save(paths, &home.join(INDEX_FILE))
}

/// Starts `finder index` and returns without waiting for it.
fn refresh_in_background() -> io::Result<()> {
    Command::new(env::current_exe()?)
        .arg("index")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0) // so Ctrl-C in the terminal doesn't stop it
        .spawn()?;
    Ok(())
}

fn refresh_if_stale(home: &Path) {
    if index::is_stale(&home.join(INDEX_FILE)) {
        if let Err(error) = refresh_in_background() {
            eprintln!("finder: can't refresh the index: {error}");
        }
    }
}

/// Loads the index, or scans and saves a new one if it can't be read.
fn load_paths(home: &Path) -> Vec<PathBuf> {
    if let Ok(paths) = index::load(&home.join(INDEX_FILE)) {
        return paths;
    }

    let paths = timed_scan(home);
    // The search still works without an index, so only warn.
    if let Err(error) = save_index(&paths, home) {
        eprintln!("finder: can't save the index: {error}");
    }
    paths
}

/// Returns the paths matching `query`, best first, then alphabetical.
fn search(query: &str, paths: Vec<PathBuf>, home: &Path) -> Vec<PathBuf> {
    // Gaps are allowed anywhere, so spaces only separate words.
    let query = query.to_lowercase().replace(' ', "");
    let mut results: Vec<(i32, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let points = score::score(&query, &searchable(&path, home))?;
            Some((points, path))
        })
        .collect();

    results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    results.into_iter().map(|(_, path)| path).collect()
}

/// Prints every match.
fn list(query: &str, home: &Path) {
    let load_start = Instant::now();
    let paths = load_paths(home);
    eprintln!("load:   {:.1?} ({} paths)", load_start.elapsed(), paths.len());

    let search_start = Instant::now();
    let results = search(query, paths, home);
    let search_time = search_start.elapsed();

    let mut out = BufWriter::new(io::stdout().lock());
    for path in &results {
        // stdout may close early, e.g. `finder | head`.
        if writeln!(out, "{}", path.display()).is_err() {
            break;
        }
    }
    drop(out); // flush before printing times

    eprintln!("search: {search_time:.1?} ({} matches)", results.len());
    refresh_if_stale(home);
}

/// Prints the best matching folder that still exists.
fn jump(query: &str, home: &Path) {
    let results = search(query, load_paths(home), home);
    let folder = results.iter().find(|path| path.is_dir());
    refresh_if_stale(home);

    match folder {
        Some(folder) => println!("{}", folder.display()),
        None => {
            eprintln!("finder: no folder matches '{query}'");
            std::process::exit(1);
        }
    }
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
