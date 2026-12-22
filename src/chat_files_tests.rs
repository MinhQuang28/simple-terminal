use std::fs;
use std::io::Write;

use serde_json::json;

use super::*;

/// A folder of files, deleted with it.
struct Folder(PathBuf);

impl Folder {
    fn new(files: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!("repodeck-chat-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("src")).unwrap();
        files.iter().for_each(|file| fs::write(dir.join(file), b"x").unwrap());
        Self(dir)
    }

    fn names(&self, files: &[ChatFile]) -> Vec<String> {
        files.iter().map(|f| f.path.strip_prefix(&self.0).unwrap_or(&f.path).display().to_string()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reads_what_was_dropped_typed_or_mentioned() {
    let dir = Folder::new(&["My Shot.pdf", "a.md", "src/main.rs"]);
    let abs = dir.0.display();
    let found = |text: &str| -> Vec<String> {
        let paths = typed_paths(text, &dir.0);
        paths.iter().map(|p| p.strip_prefix(&dir.0).unwrap().display().to_string()).collect()
    };
    assert_eq!(found(&format!("xem {abs}/My\\ Shot.pdf nhé")), ["My Shot.pdf"]);
    assert_eq!(found(&format!("don't miss '{abs}/My Shot.pdf', {abs}/a.md.")), ["My Shot.pdf", "a.md"]);
    assert_eq!(found("fix @src/main.rs and @src, @\"My Shot.pdf\""), ["src/main.rs", "src", "My Shot.pdf"]);
    assert!(found(&format!("a.md {abs} {abs}/gone.md /effort @nobody @ mail@a.md")).is_empty());
}

#[test]
fn reads_each_way_a_transcript_records_a_file() {
    let names = |event: Value| -> Vec<String> {
        attached(&event.to_string()).iter().map(|f| f.path.display().to_string()).collect()
    };
    let source = json!([{"type": "text", "text": "[Image: source: /t/My shot.png]"}]);
    let meta = json!({"type": "user", "isMeta": true, "cwd": "/r", "timestamp": "2026-12-21T02:02:15.865Z",
        "message": {"content": source}});
    assert_eq!(attached(&meta.to_string()), [ChatFile { path: "/t/My shot.png".into(), added: 1_797_818_535 }]);
    let queued = |kind: &str| {
        json!({"type": "attachment", "attachment": {"type": "queued_command", "origin": {"kind": kind},
            "prompt": [{"type": "text", "text": "[Image #1]"}], "inlinedImagePaths": ["/t/a.png", "/t/b.png"]}})
    };
    assert_eq!(names(queued("human")), ["/t/a.png", "/t/b.png"]);
    assert!(names(queued("task-notification")).is_empty());
    let file = json!({"type": "attachment", "attachment": {"type": "file", "filename": "/r/a.rs"}});
    assert_eq!(names(file), ["/r/a.rs"]);

    let typed = |extra: Value| {
        let mut event = json!({"type": "user", "message": {"content": "see /etc/hosts"}});
        event.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        names(event)
    };
    assert_eq!(typed(json!({"origin": {"kind": "human"}})), ["/etc/hosts"]);
    assert!(typed(json!({"isCompactSummary": true})).is_empty());
    assert!(typed(json!({"message": {"content": "<command-name>/etc/hosts</command-name>"}})).is_empty());
    let result = json!([{"type": "tool_result", "content": "/etc/hosts"}]);
    assert!(typed(json!({"message": {"content": result}})).is_empty());
}

#[test]
fn reads_on_from_the_last_whole_line_and_lists_the_newest_first() {
    let dir = Folder::new(&["a.md", "src/main.rs"]);
    let path = dir.0.join("chat.jsonl");
    let prompt = |text: &str, second: u32| {
        json!({"type": "user", "cwd": dir.0, "message": {"content": text},
            "timestamp": format!("1970-01-01T00:00:{second:02}Z")})
        .to_string()
    };
    let mut transcript = File::create(&path).unwrap();
    let half = prompt("@src/main.rs", 2);
    write!(transcript, "{}\n{}", prompt("@a.md", 1), &half[..20]).unwrap();
    let mut files = Vec::new();
    let read_to = scan(&path, 0, &mut files).unwrap();
    assert_eq!(dir.names(&files), ["a.md"]);

    writeln!(transcript, "{}", &half[20..]).unwrap();
    let read_to = scan(&path, read_to, &mut files).unwrap();
    assert_eq!(dir.names(&files), ["src/main.rs", "a.md"]);

    writeln!(transcript, "{}", prompt("@a.md again", 3)).unwrap();
    scan(&path, read_to, &mut files).unwrap();
    assert_eq!(dir.names(&files), ["a.md", "src/main.rs"], "attached again, listed once");
    assert_eq!(files[0].added, 3);
}
