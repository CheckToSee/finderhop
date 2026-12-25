mod index;
mod options;
mod project;
mod score;
mod visits;

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use options::Options;

/// Folder names to skip at any depth.
const SKIP: [&str; 4] = [".git", "node_modules", "target", "Library"];

const USAGE: &str = "\
usage: finder search [--files | --folders] [--project] [--limit <n>] [--times] <query>
       finder index
       finder visit <folder>";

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
        [command, rest @ ..] if command == "search" => match options::parse(rest) {
            Some(options) => search(&options, &home),
            None => exit_with_usage(),
        },
        [command, folder] if command == "visit" => {
            let file = home.join(VISITS_FILE);
            if let Err(error) = visits::record(Path::new(folder), now(), &file) {
                eprintln!("finder: can't save the visit: {error}");
                std::process::exit(1);
            }
        }
        _ => exit_with_usage(),
    }
}

fn exit_with_usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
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
fn rank(
    query: &str,
    paths: Vec<PathBuf>,
    root: &Path,
    bonuses: &HashMap<PathBuf, i32>,
) -> Vec<PathBuf> {
    // Gaps are allowed anywhere, so spaces only separate words.
    let query = query.to_lowercase().replace(' ', "");
    let mut results: Vec<(i32, PathBuf)> = paths
        .into_iter()
        .filter_map(|path| {
            let points = score::score(&query, &searchable(&path, root))?;
            let bonus = bonuses.get(&path).unwrap_or(&0);
            Some((points + bonus, path))
        })
        .collect();

    results.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    results.into_iter().map(|(_, path)| path).collect()
}

/// Returns the top of the current git project, or exits if there isn't one.
fn current_project() -> PathBuf {
    let folder = env::current_dir().unwrap_or_default();
    project::root(&folder).unwrap_or_else(|| {
        eprintln!("finder: not in a git project");
        std::process::exit(1);
    })
}

/// Prints the matches that fit `options`, best first.
fn search(options: &Options, home: &Path) {
    let load_start = Instant::now();
    let (root, paths) = if options.project {
        let root = current_project();
        let paths = scan(&root);
        (root, paths)
    } else {
        (home.to_path_buf(), load_paths(home))
    };
    let load_time = load_start.elapsed();
    let loaded = paths.len();

    let search_start = Instant::now();
    let bonuses = visits::bonuses(now(), &home.join(VISITS_FILE));
    let results: Vec<PathBuf> = rank(&options.query, paths, &root, &bonuses)
        .into_iter()
        .filter(|path| options.kind.accepts(path))
        .take(options.limit)
        .collect();
    let search_time = search_start.elapsed();

    let mut out = BufWriter::new(io::stdout().lock());
    for path in &results {
        // stdout may close early, e.g. `finder | head`.
        if writeln!(out, "{}", path.display()).is_err() {
            break;
        }
    }
    drop(out); // flush before printing times

    if options.times {
        eprintln!("load:   {load_time:.1?} ({loaded} paths)");
        eprintln!("search: {search_time:.1?} ({} results)", results.len());
    }
    if !options.project {
        refresh_if_stale(home);
    }

    if results.is_empty() {
        eprintln!("finder: nothing matches '{}'", options.query);
        std::process::exit(1);
    }
}

/// Lowercase path relative to `root`.
fn searchable(path: &Path, root: &Path) -> String {
    let below_root = path.strip_prefix(root).unwrap_or(path);
    below_root.to_string_lossy().to_lowercase()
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
