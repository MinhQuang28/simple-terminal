//! Editor commands bound in the keymap (`editor.*`), queued by the app's shortcuts and run by the
//! editor showing the file. The built-in editor is a viewer with light editing: anything heavier
//! goes to the external editor, at the cursor.

/// A selection as (anchor, cursor) character indices.
pub type Sel = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorCommand {
    /// Asks the app for the definition of the word at the cursor.
    Definition { peek: bool },
    /// Asks the app to open the file in the external editor at the cursor.
    OpenExternally,
}

impl EditorCommand {
    /// The command a keymap name (`editor.definition`) stands for.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "editor.definition" => Self::Definition { peek: false },
            "editor.peek_definition" => Self::Definition { peek: true },
            "editor.open_externally" => Self::OpenExternally,
            _ => return None,
        })
    }
}

/// What a command asks of the app beyond the text.
pub enum Request {
    Definition {
        word: String,
        peek: bool,
    },
    /// One-based line and column of the cursor.
    OpenExternally {
        line: u32,
        col: u32,
    },
}

/// Runs `command` on `text` with the cursor's selection `primary`.
pub fn run(command: EditorCommand, text: &str, primary: Sel) -> Option<Request> {
    match command {
        EditorCommand::Definition { peek } => {
            let (start, end) = match primary {
                (a, b) if a != b => (a.min(b), a.max(b)),
                (_, at) => word_at(text, at)?,
            };
            let word: String = text.chars().skip(start).take(end - start).collect();
            Some(Request::Definition { word, peek })
        }
        EditorCommand::OpenExternally => {
            let (line, col) = line_col(text, primary.1);
            Some(Request::OpenExternally { line, col })
        }
    }
}

/// One-based line and column of character index `at`.
fn line_col(text: &str, at: usize) -> (u32, u32) {
    let (mut line, mut col) = (1u32, 1u32);
    for c in text.chars().take(at) {
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The word around character `at`, if there is one.
pub fn word_at(text: &str, at: usize) -> Option<Sel> {
    let chars: Vec<char> = text.chars().collect();
    let touches = |i: usize| chars.get(i).is_some_and(|c| is_word(*c));
    let at = if touches(at) {
        at
    } else if at > 0 && touches(at - 1) {
        at - 1
    } else {
        return None;
    };
    let start = (0..=at).rev().take_while(|i| touches(*i)).last()?;
    let end = (at..chars.len()).take_while(|i| touches(*i)).last()? + 1;
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_from_one() {
        assert_eq!(line_col("ab\ncd", 0), (1, 1));
        assert_eq!(line_col("ab\ncd", 4), (2, 2));
    }

    #[test]
    fn word_at_finds_the_word_touching_the_cursor() {
        assert_eq!(word_at("let foo_bar = 1", 6), Some((4, 11)));
        assert_eq!(word_at("foo ", 3), Some((0, 3)));
        assert_eq!(word_at(" = ", 1), None);
    }
}
