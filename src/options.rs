use std::path::Path;

#[derive(Debug, PartialEq)]
pub enum Kind {
    Any,
    Files,
    Folders,
}

impl Kind {
    pub fn accepts(&self, path: &Path) -> bool {
        match self {
            Kind::Any => true,
            Kind::Files => path.is_file(),
            Kind::Folders => path.is_dir(),
        }
    }
}

/// Options for `finder search`.
#[derive(Debug, PartialEq)]
pub struct Options {
    pub kind: Kind,
    pub project: bool,
    pub limit: usize,
    pub times: bool,
    pub query: String,
}

/// Reads the words after `finder search`, or returns `None` if they're invalid.
pub fn parse(args: &[String]) -> Option<Options> {
    let mut options = Options {
        kind: Kind::Any,
        project: false,
        limit: usize::MAX,
        times: false,
        query: String::new(),
    };
    let mut words: Vec<&str> = Vec::new();
    let mut args = args.iter().map(String::as_str);

    while let Some(arg) = args.next() {
        match arg {
            "--files" => options.kind = Kind::Files,
            "--folders" => options.kind = Kind::Folders,
            "--project" => options.project = true,
            "--limit" => options.limit = args.next()?.parse().ok()?,
            "--times" => options.times = true,
            // Everything after `--` is part of the query.
            "--" => words.extend(args.by_ref()),
            _ if arg.starts_with("--") => return None,
            _ => words.push(arg),
        }
    }

    if words.is_empty() {
        return None;
    }
    options.query = words.join(" ");
    Some(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_words(words: &[&str]) -> Option<Options> {
        let args: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        parse(&args)
    }

    #[test]
    fn plain_query_has_no_limits() {
        let options = parse_words(&["my", "notes"]).unwrap();
        assert_eq!(options.query, "my notes");
        assert_eq!(options.kind, Kind::Any);
        assert_eq!(options.limit, usize::MAX);
        assert!(!options.project);
        assert!(!options.times);
    }

    #[test]
    fn flags_can_go_anywhere() {
        let before = parse_words(&["--folders", "--limit", "8", "notes"]);
        let after = parse_words(&["notes", "--limit", "8", "--folders"]);
        assert!(before.is_some());
        assert_eq!(before, after);
    }

    #[test]
    fn project_combines_with_other_flags() {
        let options = parse_words(&["--project", "--files", "notes"]).unwrap();
        assert!(options.project);
        assert_eq!(options.kind, Kind::Files);
    }

    #[test]
    fn double_dash_ends_the_flags() {
        let options = parse_words(&["--files", "--", "--limit"]).unwrap();
        assert_eq!(options.query, "--limit");
        assert_eq!(options.kind, Kind::Files);
    }

    #[test]
    fn mistakes_are_rejected() {
        assert_eq!(parse_words(&[]), None);
        assert_eq!(parse_words(&["--folder", "notes"]), None);
        assert_eq!(parse_words(&["notes", "--limit"]), None);
        assert_eq!(parse_words(&["notes", "--limit", "many"]), None);
    }
}
