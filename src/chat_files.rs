//! The files the user attached to a Claude Code conversation, read off its transcript: pasted
//! images, files dropped on the prompt or typed as a path, and `@` mentions.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

const CHECK_EVERY: Duration = Duration::from_secs(1);
/// What Claude Code notes beside each image of a prompt.
const IMAGE_SOURCE: &str = "[Image: source: ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatFile {
    pub path: PathBuf,
    /// Unix seconds of the prompt it was last attached to.
    pub added: u64,
}

struct Chat {
    checked: Instant,
    scanning: bool,
    /// Size of the transcript when last read, and up to where its lines were complete.
    len: u64,
    read_to: u64,
    /// Newest first.
    files: Arc<[ChatFile]>,
}

/// Attached files per transcript, read on background threads as transcripts run to tens of
/// megabytes; only what was added is read again.
#[derive(Clone)]
pub struct ChatFiles {
    chats: Arc<Mutex<HashMap<PathBuf, Chat>>>,
    ctx: egui::Context,
}

impl ChatFiles {
    pub fn new(ctx: egui::Context) -> Self {
        Self { chats: Arc::default(), ctx }
    }

    /// The files attached to the conversation in `transcript` as last read, newest first.
    pub fn of(&self, transcript: &Path) -> Arc<[ChatFile]> {
        let Ok(mut chats) = self.chats.lock() else { return Arc::default() };
        let known = chats.contains_key(transcript);
        let chat = chats.entry(transcript.to_path_buf()).or_insert_with(|| Chat {
            checked: Instant::now(),
            scanning: false,
            len: 0,
            read_to: 0,
            files: Arc::default(),
        });
        if !chat.scanning && (!known || chat.checked.elapsed() >= CHECK_EVERY) {
            chat.checked = Instant::now();
            let len = transcript.metadata().map_or(chat.len, |m| m.len());
            if len != chat.len {
                // A shorter one was written anew.
                let anew = len < chat.read_to;
                let from = if anew { 0 } else { chat.read_to };
                let files = if anew { Vec::new() } else { chat.files.to_vec() };
                (chat.len, chat.scanning) = (len, true);
                self.spawn_scan(transcript.to_path_buf(), from, files);
            }
        }
        chat.files.clone()
    }

    fn spawn_scan(&self, transcript: PathBuf, from: u64, mut files: Vec<ChatFile>) {
        let this = self.clone();
        let spawned = thread::Builder::new().name("chat-files".into()).spawn(move || {
            let read_to = scan(&transcript, from, &mut files).unwrap_or_else(|err| {
                log::warn!("Failed to read {}: {err}", transcript.display());
                from
            });
            if let Some(chat) = this.chats.lock().ok().as_mut().and_then(|c| c.get_mut(&transcript)) {
                (chat.scanning, chat.read_to, chat.files) = (false, read_to, files.into());
            }
            this.ctx.request_repaint();
        });
        if let Err(err) = spawned {
            log::error!("Failed to start reading a conversation's files: {err}");
        }
    }
}

/// Adds the files attached after byte `from` to `files`; returns where the last whole line ends.
fn scan(transcript: &Path, from: u64, files: &mut Vec<ChatFile>) -> std::io::Result<u64> {
    let mut reader = BufReader::new(File::open(transcript)?);
    reader.seek(SeekFrom::Start(from))?;
    let (mut read_to, mut line) = (from, Vec::new());
    loop {
        line.clear();
        let read = reader.read_until(b'\n', &mut line)?;
        // Nothing left, or a line still being written.
        if line.last() != Some(&b'\n') {
            return Ok(read_to);
        }
        read_to += read as u64;
        for file in attached(&String::from_utf8_lossy(&line)) {
            files.retain(|known| known.path != file.path);
            files.insert(0, file);
        }
    }
}

/// The files a transcript line says the user attached.
fn attached(line: &str) -> Vec<ChatFile> {
    // Most lines are replies and tool results, many of them long: told apart without parsing.
    let prompt = line.contains(r#""type":"user""#) && !line.contains(r#""tool_result""#);
    if !prompt && !line.contains(r#""type":"attachment""#) {
        return Vec::new();
    }
    let Ok(event) = serde_json::from_str::<Value>(line) else { return Vec::new() };
    let cwd = Path::new(event["cwd"].as_str().unwrap_or("/"));
    let text = |key: &Value| key.as_str().map(PathBuf::from);
    let paths = if event["type"] == "user" {
        prompt_files(&event, cwd)
    } else {
        let attachment = &event["attachment"];
        match attachment["type"].as_str() {
            Some("file" | "already_read_file" | "pdf_reference") => {
                text(&attachment["filename"]).into_iter().collect()
            }
            Some("directory") => text(&attachment["path"]).into_iter().collect(),
            // Sent while Claude was working.
            Some("queued_command") if typed_by_user(attachment) => {
                let images = attachment["inlinedImagePaths"].as_array().into_iter().flatten();
                let mut paths: Vec<PathBuf> = images.filter_map(text).collect();
                paths.extend(texts(&attachment["prompt"]).flat_map(|text| typed_paths(text, cwd)));
                paths
            }
            _ => Vec::new(),
        }
    };
    let time = event["timestamp"].as_str().and_then(|t| t.parse::<jiff::Timestamp>().ok());
    let added = time.map_or(0, |t| t.as_second().max(0) as u64);
    paths.into_iter().map(|path| ChatFile { path: cwd.join(path), added }).collect()
}

fn prompt_files(event: &Value, cwd: &Path) -> Vec<PathBuf> {
    let content = &event["message"]["content"];
    if event["isMeta"] == true {
        let lines = texts(content).flat_map(str::lines);
        return lines
            .filter_map(|line| line.trim().strip_prefix(IMAGE_SOURCE)?.strip_suffix(']'))
            .map(PathBuf::from)
            .collect();
    }
    // The summary a compacted conversation starts over with names files of its own.
    if event["isCompactSummary"] == true || !typed_by_user(event) {
        return Vec::new();
    }
    texts(content).flat_map(|text| typed_paths(text, cwd)).collect()
}

/// Whether a prompt came from the user, not from a task reporting back.
fn typed_by_user(prompt: &Value) -> bool {
    prompt["origin"]["kind"].as_str().is_none_or(|kind| kind == "human")
}

/// The texts of a prompt, which is one string or a list of blocks.
fn texts(content: &Value) -> impl Iterator<Item = &str> {
    let blocks = content.as_array().into_iter().flatten().filter_map(|block| block["text"].as_str());
    // What starts with a tag was put there by Claude Code.
    content.as_str().into_iter().chain(blocks).filter(|text| !text.starts_with('<'))
}

/// The files `text` names by a whole path, as dropping one on the prompt types it, or after an "@".
fn typed_paths(text: &str, cwd: &Path) -> Vec<PathBuf> {
    let found = words(text).into_iter().filter_map(|word| {
        let word = word.trim_end_matches([',', ';', ':', '.', ')', '?', '!']);
        let mention = word.strip_prefix('@');
        let path = mention.unwrap_or(word);
        let path = match path.strip_prefix("~/") {
            Some(rest) => PathBuf::from(std::env::var_os("HOME")?).join(rest),
            None if path.starts_with('/') || (mention.is_some() && !path.is_empty()) => cwd.join(path),
            None => return None,
        };
        (path.is_file() || (mention.is_some() && path.is_dir())).then_some(path)
    });
    found.collect()
}

/// Splits `text` at white space that is neither escaped nor quoted, as a shell would.
fn words(text: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), String::new(), None);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek().is_some_and(|next| !next.is_alphanumeric()) => word.extend(chars.next()),
            _ if quote == Some(c) => quote = None,
            // An apostrophe within a word quotes nothing.
            '"' | '\'' | '`' if quote.is_none() && (word.is_empty() || word == "@") => quote = Some(c),
            // A quote never closed ends with its line.
            '\n' => {
                quote = None;
                words.push(std::mem::take(&mut word));
            }
            c if c.is_whitespace() && quote.is_none() => words.push(std::mem::take(&mut word)),
            c => word.push(c),
        }
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    words
}

#[cfg(test)]
#[path = "chat_files_tests.rs"]
mod tests;
