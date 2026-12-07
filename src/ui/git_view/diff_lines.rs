//! A unified diff as numbered rows for the Git view, keeping each row's index into
//! `raw.split('\n')`, the line ids `git_plus::patch` builds partial patches from.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hunk,
    Added,
    Removed,
    Context,
    /// "\ No newline at end of file", binary notices, renames.
    Meta,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: usize,
    pub kind: Kind,
    pub old: Option<u32>,
    pub new: Option<u32>,
    pub text: String,
}

/// Rows beyond this are dropped so huge diffs stay responsive.
pub const MAX_ROWS: usize = 20_000;

pub fn parse(raw: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    let (mut old, mut new, mut in_hunk) = (0, 0, false);
    for (id, line) in raw.split('\n').enumerate() {
        if rows.len() >= MAX_ROWS {
            break;
        }
        let row = |kind, old, new, text: &str| Row { id, kind, old, new, text: text.to_string() };
        if line.starts_with("@@") {
            in_hunk = true;
            (old, new) = crate::git_plus::patch::hunk_starts(line);
            rows.push(row(Kind::Hunk, None, None, line));
            continue;
        }
        if !in_hunk || line.starts_with("diff --git") {
            in_hunk = false;
            let meta = ["Binary files", "rename ", "new file", "deleted file"];
            if meta.iter().any(|m| line.starts_with(m)) {
                rows.push(row(Kind::Meta, None, None, line));
            }
            continue;
        }
        match line.as_bytes().first() {
            Some(b'+') => {
                rows.push(row(Kind::Added, None, Some(new), &line[1..]));
                new += 1;
            }
            Some(b'-') => {
                rows.push(row(Kind::Removed, Some(old), None, &line[1..]));
                old += 1;
            }
            Some(b' ') => {
                rows.push(row(Kind::Context, Some(old), Some(new), &line[1..]));
                (old, new) = (old + 1, new + 1);
            }
            Some(b'\\') => rows.push(row(Kind::Meta, None, None, line)),
            _ => {}
        }
    }
    rows
}

/// Indexes of rows that start a run of changes, for jumping between them.
pub fn change_starts(rows: &[Row]) -> Vec<usize> {
    let changed = |r: &Row| matches!(r.kind, Kind::Added | Kind::Removed);
    (0..rows.len()).filter(|&i| changed(&rows[i]) && (i == 0 || !changed(&rows[i - 1]))).collect()
}

/// A file with conflict markers, as rows: markers as hunk rows, everything else as context.
pub fn conflict_rows(text: &str) -> Vec<Row> {
    text.split('\n')
        .take(MAX_ROWS)
        .enumerate()
        .map(|(i, line)| {
            let marker = ["<<<<<<<", "=======", ">>>>>>>", "|||||||"].iter().any(|m| line.starts_with(m));
            let kind = if marker { Kind::Hunk } else { Kind::Context };
            Row { id: i, kind, old: None, new: Some(i as u32 + 1), text: line.to_string() }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_lines_and_keeps_raw_ids() {
        let raw = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,2 +1,2 @@\n-one\n+ONE\n two\n\\ No newline at end of file";
        let rows = parse(raw);
        let kinds: Vec<Kind> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [Kind::Hunk, Kind::Removed, Kind::Added, Kind::Context, Kind::Meta]);
        assert_eq!((rows[1].id, rows[1].old, rows[2].new), (4, Some(1), Some(1)));
        assert_eq!((rows[3].old, rows[3].new), (Some(2), Some(2)));
        assert_eq!(change_starts(&rows), [1]);
    }
}
