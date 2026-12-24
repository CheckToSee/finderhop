/// Per matched letter that directly follows another match.
const IN_A_ROW: i32 = 10;
/// Per matched letter at the start of a word.
const WORD_START: i32 = 10;
/// Whole query matches within the file name.
const IN_NAME: i32 = 30;
/// Scaled by query length / file name length.
const FILLS_NAME: usize = 80;
/// One point off per this many characters of path.
const LETTERS_PER_PENALTY: usize = 5;
/// Off for a path with a hidden file or folder in it.
const HIDDEN: i32 = 20;

/// Fuzzy score of `query` against `path`, or `None` if it doesn't match.
/// Both must be lowercase.
pub fn score(query: &str, path: &str) -> Option<i32> {
    let name = path.rsplit('/').next().unwrap_or(path);

    let points = match fit(query, name) {
        Some(points) => {
            let name_length = name.chars().count().max(1);
            let filled = FILLS_NAME * query.chars().count() / name_length;
            points + IN_NAME + filled as i32
        }
        None => fit(query, path)?,
    };

    let mut penalty = (path.chars().count() / LETTERS_PER_PENALTY) as i32;
    if path.split('/').any(|part| part.starts_with('.')) {
        penalty += HIDDEN;
    }
    Some(points - penalty)
}

/// Greedy in-order match of `query` in `text`.
fn fit(query: &str, text: &str) -> Option<i32> {
    let mut wanted = query.chars().peekable();
    let mut points = 0;
    let mut previous = '/'; // first letter is a word start
    let mut previous_matched = false;

    for letter in text.chars() {
        let matched = wanted.peek() == Some(&letter);
        if matched {
            wanted.next();
            if previous_matched {
                points += IN_A_ROW;
            }
            if matches!(previous, '/' | '-' | '_' | '.' | ' ') {
                points += WORD_START;
            }
        }
        previous = letter;
        previous_matched = matched;
    }

    if wanted.peek().is_none() {
        Some(points)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_can_have_gaps() {
        assert!(score("fndr", "code/finder").is_some());
    }

    #[test]
    fn letters_must_be_in_order() {
        assert_eq!(score("rdnf", "code/finder"), None);
    }

    #[test]
    fn every_letter_must_be_found() {
        assert_eq!(score("finders", "code/finder"), None);
        assert_eq!(score("ff", "code/finder"), None);
    }

    #[test]
    fn query_can_span_folders() {
        assert!(score("code/fin", "code/finder").is_some());
    }

    #[test]
    fn letters_in_a_row_win() {
        assert!(score("find", "finder") > score("find", "fxixnd"));
    }

    #[test]
    fn word_starts_win() {
        assert!(score("mn", "my-notes") > score("mn", "amended"));
    }

    #[test]
    fn file_name_beats_parent_folder() {
        assert!(score("finder", "code/finder") > score("finder", "finder/code"));
    }

    #[test]
    fn filling_more_of_the_name_wins() {
        assert!(score("fndr", "code/finder") > score("fndr", "docs/fn.drop.html"));
    }

    #[test]
    fn visible_path_beats_hidden_one() {
        assert!(score("fndr", "desktop/programming/finder") > score("fndr", ".cache/finder"));
    }

    #[test]
    fn hidden_paths_still_match() {
        assert!(score("fish", ".config/fish").is_some());
    }

    #[test]
    fn dot_inside_a_name_is_not_hidden() {
        assert!(score("notes", "docs/notes.txt") > score("notes", "docs/.notes.txt"));
    }

    #[test]
    fn shorter_path_wins() {
        assert!(score("finder", "code/finder") > score("finder", "code/old/backup/finder"));
    }
}
