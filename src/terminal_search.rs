//! Search across every running pane's output: a snapshot of each pane's text, taken once when
//! the search opens, is searched as the query changes, without holding any terminal's lock.

use std::ops::Range;

use regex::Regex;
use uuid::Uuid;

/// Lines kept per pane, the newest.
pub const LINES_PER_PANE: usize = 5000;
/// Matches listed per pane and in all, so a common word stays quick to show.
const PER_PANE: usize = 50;
const TOTAL: usize = 400;

/// One pane's output as it was when the search opened.
pub struct PaneText {
    pub pane: Uuid,
    pub place: String,
    /// Line number (negative in the history) and text.
    pub lines: Vec<(i32, String)>,
}

pub struct Hit {
    pub line: i32,
    pub text: String,
    /// Byte ranges of the matches within `text`.
    pub ranges: Vec<Range<usize>>,
}

/// A pane's matches, the newest first.
pub struct PaneHits {
    pub pane: Uuid,
    pub place: String,
    pub hits: Vec<Hit>,
    /// More matched than are listed.
    pub more: bool,
}

/// The matches of `regex` in `panes`, each pane's newest first; panes without any are left out.
pub fn search(panes: &[PaneText], regex: &Regex) -> Vec<PaneHits> {
    let mut total = 0;
    let mut found = Vec::new();
    for pane in panes {
        if total >= TOTAL {
            break;
        }
        let mut hits = Vec::new();
        let mut more = false;
        for (line, text) in pane.lines.iter().rev() {
            let ranges: Vec<Range<usize>> =
                regex.find_iter(text).map(|m| m.range()).filter(|r| !r.is_empty()).collect();
            if ranges.is_empty() {
                continue;
            }
            if hits.len() == PER_PANE || total == TOTAL {
                more = true;
                break;
            }
            hits.push(Hit { line: *line, text: text.clone(), ranges });
            total += 1;
        }
        if !hits.is_empty() {
            found.push(PaneHits { pane: pane.pane, place: pane.place.clone(), hits, more });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(place: &str, lines: &[&str]) -> PaneText {
        let lines = lines.iter().enumerate().map(|(i, l)| (i as i32 - 1, l.to_string())).collect();
        PaneText { pane: Uuid::new_v4(), place: place.into(), lines }
    }

    #[test]
    fn finds_matches_in_every_pane_newest_first() {
        let panes = [pane("api · tests", &["error: one", "ok", "error: two"]), pane("web", &["fine"])];
        let found = search(&panes, &Regex::new("error").unwrap());
        assert_eq!(found.len(), 1, "a pane without matches is left out");
        let lines: Vec<i32> = found[0].hits.iter().map(|h| h.line).collect();
        assert_eq!(lines, [1, -1]);
        assert_eq!(found[0].hits[0].ranges, std::slice::from_ref(&(0..5)));
    }

    #[test]
    fn a_pane_lists_a_bounded_number_of_matches() {
        let many: Vec<String> = (0..80).map(|i| format!("warn {i}")).collect();
        let refs: Vec<&str> = many.iter().map(String::as_str).collect();
        let found = search(&[pane("log", &refs)], &Regex::new("warn").unwrap());
        assert_eq!(found[0].hits.len(), PER_PANE);
        assert!(found[0].more);
    }
}
