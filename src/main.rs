mod index;
mod score;
mod visits;

use std::env;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Folder names to skip at any depth.
const SKIP: [&str; 4] = [".git", "node_modules", "target", "Library"];

/// How many folders to offer as completions.
const SUGGESTIONS: usize = 8;

/// Where the index is saved, relative to the home folder.
const INDEX_FILE: &str = ".cache/finder/paths";

/// Where visits are saved, relative to the home folder.
const VISITS_FILE: &str = ".local/share/finder/visits";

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
        [command, query] if command == "folders" => {
            for folder in best_folders(query, &home, SUGGESTIONS) {
                println!("{}", folder.display());
            }
        }
        [command, folder] if command == "visit" => {
            let file = home.join(VISITS_FILE);
            if let Err(error) = visits::record(Path::new(folder), now(), &file) {
                eprintln!("finder: can't save the visit: {error}");
                std::process::exit(1);
            }
        }
        _ => {
            eprintln!("usage: finder list <query>");
            eprintln!("       finder jump <query>");
            eprintln!("       finder folders <query>");
            eprintln!("       finder visit <folder>");
            eprintln!("       finder index");
            std::process::exit(2);
        }
    }
}

/// Seconds since 1970.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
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
    let bonuses = visits::bonuses(now(), &home.join(VISITS_FILE));
    let mut results: Vec<(i32, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let points = score::score(&query, &searchable(&path, home))?;
            let bonus = bonuses.get(&path).unwrap_or(&0);
            Some((points + bonus, path))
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

/// Returns up to `limit` matching folders that still exist, best first.
fn best_folders(query: &str, home: &Path, limit: usize) -> Vec<PathBuf> {
    let folders = search(query, load_paths(home), home)
        .into_iter()
        .filter(|path| path.is_dir())
        .take(limit)
        .collect();
    refresh_if_stale(home);
    folders
}

/// Prints the best matching folder.
fn jump(query: &str, home: &Path) {
    match best_folders(query, home, 1).first() {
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
