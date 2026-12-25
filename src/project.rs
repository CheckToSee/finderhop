use std::path::{Path, PathBuf};

/// Finds the git project containing `folder`, looking upwards for `.git`.
pub fn root(folder: &Path) -> Option<PathBuf> {
    folder
        .ancestors()
        .find(|parent| parent.join(".git").exists())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_the_nearest_project() {
        let base = std::env::temp_dir().join(format!("finder-project-{}", std::process::id()));
        let outer = base.join("outer");
        let inner = outer.join("libs/inner");
        fs::create_dir_all(outer.join(".git")).unwrap();
        fs::create_dir_all(inner.join("src/deep")).unwrap();
        // Worktrees and submodules have a .git file instead of a folder.
        fs::write(inner.join(".git"), "").unwrap();

        let from_top = root(&outer);
        let from_libs = root(&outer.join("libs"));
        let from_deep = root(&inner.join("src/deep"));
        fs::remove_dir_all(&base).unwrap();

        assert_eq!(from_top, Some(outer.clone()));
        assert_eq!(from_libs, Some(outer));
        assert_eq!(from_deep, Some(inner));
    }
}
