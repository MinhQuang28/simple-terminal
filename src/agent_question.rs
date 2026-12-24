//! The question an agent's reply ends with, and the short answers that can be sent to it without
//! opening its pane. It is looked for in the last paragraph alone: that is where agents put what
//! they stop for, and a question further up has usually been dealt with below it.

use std::path::PathBuf;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;

use crate::git_status::GitStatus;
use crate::model::now_secs;

/// How long after the user last had it in front of them an unanswered question comes back.
const RETURNS_AFTER: Duration = Duration::from_secs(60);
/// Branches that ship: nothing is pushed to them by a quick reply.
const SHIPPING: &[&str] = &["main", "master", "prod", "production"];
/// What an English question a yes answers starts with.
const ASKS_WHETHER: &[&str] = &[
    "do", "does", "did", "is", "are", "can", "could", "should", "shall", "will", "would", "may", "have",
    "has", "want", "ok", "okay", "ready",
];

static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[([^\]\n]*)\]\([^)\s]*\)").expect("valid pattern"));
static LINE_MARK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*(?:#+|>)[ \t]+").expect("valid pattern"));
static BULLET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*[-*+][ \t]+").expect("valid pattern"));
/// Where a sentence ends: a mark after words, not one inside a version, an address or `a?.b`.
static SENTENCE_END: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"[.!?…:;]+["'”’»)\]]*(?:\s|$)|\n"#).expect("valid pattern"));
static ASIDE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^()]*\)").expect("valid pattern"));

/// A question an agent ended its turn with, until it is answered or dismissed.
#[derive(Clone, Debug)]
pub struct Question {
    pub text: String,
    /// The folder the agent was working in, if its hook says.
    pub cwd: Option<PathBuf>,
    /// When it was asked, in Unix seconds.
    pub asked_at: u64,
    seen: Option<Instant>,
}

impl Question {
    /// The question `reply` ends with, as plain text, from an agent working in `cwd`.
    pub fn in_reply(reply: &str, cwd: Option<PathBuf>) -> Option<Self> {
        let text = plain(last_paragraph(reply)?);
        (!questions(&text).is_empty()).then(|| Self { text, cwd, asked_at: now_secs(), seen: None })
    }

    /// The user has it in front of them.
    pub fn note_seen(&mut self) {
        self.seen = Some(Instant::now());
    }

    /// How long until it is worth bringing up again; `None` when it is now.
    pub fn returns_in(&self) -> Option<Duration> {
        RETURNS_AFTER.checked_sub(self.seen?.elapsed()).filter(|left| !left.is_zero())
    }
}

/// Short answers to a question, each word for word what is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replies {
    pub yes: &'static str,
    /// Left out when there is nothing to push, or the question is about pushing already.
    pub push: Option<Push>,
}

/// Yes, with the work committed and pushed as well.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Push {
    /// The branch it is pushed to.
    pub branch: String,
    /// The answer naming that branch, and a shorter one for where that doesn't fit.
    pub named: String,
    pub short: String,
}

/// The short answers to `question`, asked in a checkout in state `git`; `None` when a yes doesn't
/// answer it.
pub fn replies(question: &str, git: Option<&GitStatus>) -> Option<Replies> {
    let yes = yes_to(question)?;
    let branch = git.and_then(work_to_push).filter(|_| !question.to_lowercase().contains("push"));
    let push = branch.map(|branch| {
        let (named, short) = match yes {
            "Có" => (format!("Có, commit push {branch}"), "Có, commit push"),
            _ => (format!("Yes, commit and push to {branch}"), "Yes, commit and push"),
        };
        Push { branch: branch.into(), named, short: short.into() }
    });
    Some(Replies { yes, push })
}

/// Yes in the language of `question`, when that answers it: it asks one thing, whether something
/// is so or should be done, and isn't a choice.
fn yes_to(question: &str) -> Option<&'static str> {
    let text = ASIDE.replace_all(question, " ");
    let [asked] = questions(&text)[..] else { return None };
    let words: Vec<String> = asked
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    let or_not = |next: Option<&String>| next.is_some_and(|w| matches!(w.as_str(), "không" | "chưa" | "not"));
    let choice = |(i, word): (usize, &String)| {
        matches!(word.as_str(), "hay" | "hoặc" | "or") && !or_not(words.get(i + 1))
    };
    if words.iter().enumerate().any(choice) {
        return None;
    }
    if matches!(words.last()?.as_str(), "không" | "nhé" | "nha" | "chứ") {
        return Some("Có");
    }
    ASKS_WHETHER.contains(&words.first()?.as_str()).then_some("Yes")
}

/// The branch a commit and push would take work to, unless it is one that ships.
fn work_to_push(git: &GitStatus) -> Option<&str> {
    let branch = git.branch.as_str();
    let work = git.changed > 0 || git.ahead > 0;
    let remote = git.upstream || git.publish_to.is_some();
    (work && remote && branch != "(detached)" && !SHIPPING.contains(&branch)).then_some(branch)
}

/// The last sentence of `text` that asks something, and what follows it.
pub fn last_question(text: &str) -> &str {
    questions(text).last().and_then(|asked| Some(&text[text.rfind(asked)?..])).unwrap_or(text)
}

/// The sentences of `text` that end in a question mark.
fn questions(text: &str) -> Vec<&str> {
    let mut start = 0;
    let mut asked = Vec::new();
    for end in SENTENCE_END.find_iter(text) {
        if end.as_str().contains('?') {
            asked.push(text[start..end.end()].trim());
        }
        start = end.end();
    }
    asked
}

/// What follows the last blank line of `reply`; `None` for a block of code.
fn last_paragraph(reply: &str) -> Option<&str> {
    let reply = reply.trim_end();
    let mut start = 0;
    let mut at = 0;
    for line in reply.split_inclusive('\n') {
        at += line.len();
        if line.trim().is_empty() {
            start = at;
        }
    }
    Some(reply[start..].trim()).filter(|last| !last.is_empty() && !last.contains("```"))
}

/// `markdown` as it reads once rendered, for a label that draws plain text: list items keep their
/// lines, and the lines a paragraph was wrapped into run on.
fn plain(markdown: &str) -> String {
    let text = LINK.replace_all(markdown, "$1");
    let text = LINE_MARK.replace_all(&text, "");
    let text = BULLET.replace_all(&text, "• ").replace("**", "").replace('`', "");
    let mut out = String::new();
    for line in text.lines().map(str::trim) {
        if !out.is_empty() {
            out.push(if line.starts_with("• ") || numbered(line) { '\n' } else { ' ' });
        }
        out.push_str(line);
    }
    out
}

/// Whether `line` is an item of a numbered list: "2. …" or "2) …".
fn numbered(line: &str) -> bool {
    line.split_once(['.', ')']).is_some_and(|(number, rest)| {
        !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) && rest.starts_with(' ')
    })
}

#[cfg(test)]
#[path = "agent_question_tests.rs"]
mod tests;
