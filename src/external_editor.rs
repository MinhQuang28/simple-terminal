//! The external editor files open in at a line: the user's command from Settings, or VS Code when
//! that is left empty and VS Code is installed.

use std::path::Path;
use std::process::Command;

use crate::model::Settings;

/// VS Code's own command-line tool, inside the app, so `code` needn't be on the PATH.
const VSCODE_CLI: &str = "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code";

/// The command template to run, with `{path}`, `{line}` and `{col}`; `None` for the built-in editor.
pub fn command(settings: &Settings) -> Option<String> {
    let configured = settings.external_editor.trim();
    if !configured.is_empty() {
        return Some(configured.to_string());
    }
    Path::new(VSCODE_CLI).exists().then(|| format!("{} -g {{path}}:{{line}}:{{col}}", quote(VSCODE_CLI)))
}

/// Runs `template` with `{path}`, `{line}` and `{col}` filled in.
pub fn open(template: &str, path: &Path, line: Option<u32>, col: Option<u32>) -> Result<(), String> {
    let command = fill(template, path, line, col);
    crate::detached::start(Command::new("/bin/sh").args(["-lc", &command])).map_err(|e| format!("{command}: {e}"))
}

fn fill(template: &str, path: &Path, line: Option<u32>, col: Option<u32>) -> String {
    template
        .replace("{path}", &quote(&path.display().to_string()))
        .replace("{line}", &line.unwrap_or(1).to_string())
        .replace("{col}", &col.unwrap_or(1).to_string())
}

/// `text` as one shell word, single-quoted.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_quotes_the_path_so_spaces_and_quotes_survive() {
        let path = Path::new("/a b/it's.rs");
        assert_eq!(
            fill("code -g {path}:{line}:{col}", path, Some(3), None),
            r"code -g '/a b/it'\''s.rs':3:1"
        );
    }

    #[test]
    fn configured_command_wins() {
        let settings = Settings { external_editor: " zed {path}:{line} ".into(), ..Settings::default() };
        assert_eq!(command(&settings).as_deref(), Some("zed {path}:{line}"));
    }
}
