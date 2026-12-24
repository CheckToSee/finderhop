use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process;
use std::time::Duration;

/// An index older than this is due a rescan.
const MAX_AGE: Duration = Duration::from_secs(5 * 60);

/// Writes `paths` to `file`, each ending in a zero byte.
pub fn save(paths: &[PathBuf], file: &Path) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }

    let mut bytes = Vec::new();
    for path in paths {
        bytes.extend_from_slice(path.as_os_str().as_bytes());
        bytes.push(0);
    }

    // Rename into place so an interrupted write can't leave a partial index.
    // The process ID keeps simultaneous saves apart.
    let temp = file.with_extension(format!("{}.tmp", process::id()));
    let result = fs::write(&temp, bytes).and_then(|_| fs::rename(&temp, file));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Is the index at `file` older than `MAX_AGE`?
pub fn is_stale(file: &Path) -> bool {
    let modified = fs::metadata(file).and_then(|info| info.modified());
    match modified {
        Ok(time) => time.elapsed().is_ok_and(|age| age > MAX_AGE),
        Err(_) => false,
    }
}

/// Reads the paths written by `save`.
pub fn load(file: &Path) -> io::Result<Vec<PathBuf>> {
    let bytes = fs::read(file)?;
    let paths = bytes
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| PathBuf::from(OsStr::from_bytes(path)))
        .collect();
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_returns_what_was_saved() {
        let folder = std::env::temp_dir().join(format!("finder-test-{}", process::id()));
        let file = folder.join("cache/paths");
        let paths = vec![
            PathBuf::from("/home/notes.txt"),
            PathBuf::from("/home/two\nlines"),
            PathBuf::from(OsStr::from_bytes(b"/home/not-utf8-\xff")),
        ];

        save(&paths, &file).unwrap();
        let loaded = load(&file).unwrap();
        fs::remove_dir_all(&folder).unwrap();

        assert_eq!(loaded, paths);
    }

    #[test]
    fn only_old_files_are_stale() {
        let path = std::env::temp_dir().join(format!("finder-stale-{}", process::id()));
        let file = fs::File::create(&path).unwrap();
        let fresh = is_stale(&path);
        file.set_modified(std::time::SystemTime::now() - MAX_AGE * 2)
            .unwrap();
        let old = is_stale(&path);
        fs::remove_file(&path).unwrap();

        assert!(!fresh);
        assert!(old);
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(load(Path::new("/no/such/index")).is_err());
    }
}
