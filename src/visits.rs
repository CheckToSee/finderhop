use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

const DAY: u64 = 24 * 60 * 60;
/// Most points a folder can earn from visits.
const MAX_BONUS: i32 = 40;

/// Adds a visit to `folder` at `now`, in seconds since 1970.
pub fn record(folder: &Path, now: u64, file: &Path) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut entry = format!("{now} ").into_bytes();
    entry.extend_from_slice(folder.as_os_str().as_bytes());
    entry.push(0);

    // One appended write per visit keeps simultaneous shells apart.
    let mut log = OpenOptions::new().create(true).append(true).open(file)?;
    log.write_all(&entry)
}

/// Returns the bonus for each visited folder. No history means no bonuses.
pub fn bonuses(now: u64, file: &Path) -> HashMap<PathBuf, i32> {
    let bytes = fs::read(file).unwrap_or_default();
    let mut bonuses = HashMap::new();

    for (time, folder) in bytes.split(|byte| *byte == 0).filter_map(parse) {
        let bonus = bonuses.entry(folder).or_insert(0);
        *bonus = (*bonus + points(now.saturating_sub(time))).min(MAX_BONUS);
    }
    bonuses
}

/// Splits an entry into its time and folder.
fn parse(entry: &[u8]) -> Option<(u64, PathBuf)> {
    let space = entry.iter().position(|byte| *byte == b' ')?;
    let time = std::str::from_utf8(&entry[..space]).ok()?.parse().ok()?;
    let folder = PathBuf::from(OsStr::from_bytes(&entry[space + 1..]));
    Some((time, folder))
}

/// Points for one visit made `age` seconds ago.
fn points(age: u64) -> i32 {
    if age < DAY {
        10
    } else if age < 7 * DAY {
        5
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 100 * DAY;

    #[test]
    fn recent_visits_are_worth_more() {
        assert!(points(0) > points(2 * DAY));
        assert!(points(2 * DAY) > points(30 * DAY));
    }

    #[test]
    fn visits_add_up_to_a_limit() {
        let file = std::env::temp_dir().join(format!("finder-visits-{}", std::process::id()));
        let often = Path::new("/home/my notes");
        let once = Path::new("/home/old");
        for _ in 0..20 {
            record(often, NOW, &file).unwrap();
        }
        record(once, NOW - 30 * DAY, &file).unwrap();
        let bonuses = bonuses(NOW, &file);
        fs::remove_file(&file).unwrap();

        assert_eq!(bonuses.get(often), Some(&MAX_BONUS));
        assert_eq!(bonuses.get(once), Some(&1));
    }

    #[test]
    fn damaged_entries_are_ignored() {
        assert!(parse(b"").is_none());
        assert!(parse(b"nospace").is_none());
        assert!(parse(b"abc /home").is_none());
    }

    #[test]
    fn missing_history_gives_no_bonuses() {
        assert!(bonuses(NOW, Path::new("/no/such/history")).is_empty());
    }
}
