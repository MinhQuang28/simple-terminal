//! Partial patches for staging, unstaging or discarding single hunks or lines, built from one
//! file's unified diff and applied with `git apply`.
//!
//! Line ids are indices into `raw.split('\n')`. Forward (stage, onto the index): unselected `-`
//! lines become context, unselected `+` lines are dropped. Reverse (unstage / discard, applied
//! with `-R`): unselected `+` lines become context, unselected `-` lines are dropped.

use std::collections::HashSet;
use std::path::Path;

use super::run;

/// The patch with only `selected` changes, or `None` when none of them is a change.
pub fn build(raw: &str, selected: &HashSet<usize>, reverse: bool) -> Option<String> {
    let lines: Vec<&str> = raw.split('\n').collect();
    let first_hunk = lines.iter().position(|l| l.starts_with("@@"))?;
    // File header: diff --git / index / --- / +++.
    let mut out: Vec<String> = lines[..first_hunk].iter().map(|l| l.to_string()).collect();
    let mut emitted = false;
    let mut i = first_hunk;
    while i < lines.len() {
        if !lines[i].starts_with("@@") {
            i += 1;
            continue;
        }
        let (old_start, new_start) = hunk_starts(lines[i]);
        let (mut body, mut old_count, mut new_count, mut changes) = (Vec::new(), 0, 0, 0);
        let mut last_kept = false;
        i += 1;
        while i < lines.len() && !lines[i].starts_with("@@") && !lines[i].starts_with("diff --git") {
            let (id, line) = (i, lines[i]);
            i += 1;
            match line.as_bytes().first() {
                Some(b' ') => {
                    body.push(line.to_string());
                    (old_count, new_count, last_kept) = (old_count + 1, new_count + 1, true);
                }
                Some(&first @ (b'-' | b'+')) => {
                    let removed = first == b'-';
                    if selected.contains(&id) {
                        body.push(line.to_string());
                        changes += 1;
                        if removed {
                            old_count += 1
                        } else {
                            new_count += 1
                        }
                        last_kept = true;
                    } else if removed != reverse {
                        // The unselected side that exists where the patch applies stays as context.
                        body.push(format!(" {}", &line[1..]));
                        (old_count, new_count, last_kept) = (old_count + 1, new_count + 1, true);
                    } else {
                        last_kept = false;
                    }
                }
                // "\ No newline at end of file" belongs to the line before it.
                Some(b'\\') if last_kept => body.push(line.to_string()),
                _ => {}
            }
        }
        if changes == 0 {
            continue;
        }
        out.push(format!("@@ -{old_start},{old_count} +{new_start},{new_count} @@"));
        out.extend(body);
        emitted = true;
    }
    emitted.then(|| out.join("\n") + "\n")
}

/// Ids of every change line in the hunk whose `@@` header is line `hunk`.
pub fn hunk_lines(raw: &str, hunk: usize) -> HashSet<usize> {
    raw.split('\n')
        .enumerate()
        .skip(hunk + 1)
        .take_while(|(_, l)| !l.starts_with("@@") && !l.starts_with("diff --git"))
        .filter(|(_, l)| l.starts_with('+') || l.starts_with('-'))
        .map(|(id, _)| id)
        .collect()
}

/// `@@ -a,b +c,d @@` → (a, c).
pub fn hunk_starts(header: &str) -> (u32, u32) {
    let mut parts = header.split(' ').skip(1);
    let start = |part: Option<&str>| {
        part.and_then(|p| p.get(1..))
            .and_then(|p| p.split(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    (start(parts.next()), start(parts.next()))
}

/// Applies `patch` to the index (`cached`) or the worktree, backwards when `reverse`.
pub fn apply(repo: &Path, patch: &str, cached: bool, reverse: bool) -> Result<(), String> {
    let mut args = vec!["apply", "--recount", "--unidiff-zero", "--whitespace=nowarn"];
    if cached {
        args.push("--cached");
    }
    if reverse {
        args.push("-R");
    }
    args.push("-");
    run(repo, &args, Some(patch), &[0]).map(drop)
}
