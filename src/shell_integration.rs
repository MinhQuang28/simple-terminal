use std::fs;
use std::path::{Path, PathBuf};

use crate::store;

/// Environment variable naming the file the shell appends command events to.
pub const EVENTS_VAR: &str = "REPODECK_SHELL_EVENTS";
/// Environment variable holding the path of the Repodeck binary, for the agent wrappers below.
pub const EXE_VAR: &str = "REPODECK_EXE";

const ZSHENV: &str = r#"# Repodeck shell integration: load the user's config, then add prompt hooks.
REPODECK_ZDOTDIR="$ZDOTDIR"
if [[ -f "$REPODECK_USER_ZDOTDIR/.zshenv" ]]; then
  ZDOTDIR="$REPODECK_USER_ZDOTDIR"
  source "$ZDOTDIR/.zshenv"
  ZDOTDIR="$REPODECK_ZDOTDIR"
fi
"#;

const ZSHRC: &str = r#"if [[ -f "$REPODECK_USER_ZDOTDIR/.zshrc" ]]; then
  ZDOTDIR="$REPODECK_USER_ZDOTDIR"
  source "$ZDOTDIR/.zshrc"
fi
# Later shells started from here read the user's own files again.
ZDOTDIR="$REPODECK_USER_ZDOTDIR"
if [[ -n "$REPODECK_SHELL_EVENTS" ]]; then
  zmodload zsh/datetime 2>/dev/null
  autoload -Uz add-zsh-hook
  __repodeck_preexec() {
    print -r -- "S	$EPOCHREALTIME	${1//$'\n'/ }" >> "$REPODECK_SHELL_EVENTS" 2>/dev/null
  }
  __repodeck_precmd() {
    local code=$?
    print -r -- "E	$EPOCHREALTIME	$code	$PWD" >> "$REPODECK_SHELL_EVENTS" 2>/dev/null
  }
  add-zsh-hook preexec __repodeck_preexec
  add-zsh-hook precmd __repodeck_precmd
fi
# Claude Code and Codex started here get Repodeck's hooks, so the pane shows their status and
# keeps their prompt box at the bottom as their own tabs do. They go through a stand-in on the
# PATH rather than a function, so scripts and aliases that start them are covered too.
[[ -n "$REPODECK_AGENT_HOOKS" ]] && path=("${REPODECK_ZDOTDIR:h}/bin" $path)
"#;

/// Agents the stand-in below is installed as.
const SHIMMED: &[&str] = &["claude", "agy", "codex"];

/// Stands in for an agent on the PATH of a pane's shell: announces an interactive start, gives
/// the agent a cleared pane, and starts the real one with Repodeck's settings (Claude Code's
/// hooks, Antigravity's status line). Codex is handed to `repodeck run-codex`, which does the same.
const AGENT_SHIM: &str = r#"#!/bin/sh
name=$(basename "$0")
self=$(cd "$(dirname "$0")" && pwd -P)
real=
IFS=:
for dir in $PATH; do
  [ -n "$dir" ] && [ "$(cd "$dir" 2>/dev/null && pwd -P)" != "$self" ] || continue
  if [ -f "$dir/$name" ] && [ -x "$dir/$name" ]; then real=$dir/$name; break; fi
done
unset IFS
[ -n "$real" ] || { echo "$name: command not found" >&2; exit 127; }
[ -n "$REPODECK_AGENT_HOOKS" ] || exec "$real" "$@"
case "$name" in
  codex)
    [ -n "$REPODECK_CODEX_WRAPPED" ] || [ ! -x "$REPODECK_EXE" ] || exec "$REPODECK_EXE" run-codex "$real" "$@"
    exec "$real" "$@" ;;
  claude) subcommands=" agents attach auth auto-mode doctor gateway import install logs mcp plugin plugins purge respawn rm setup-token stop kill ultrareview update upgrade " ;;
  agy) subcommands=" acp agent agents changelog help install mcp mic-serve models plugin plugins remote-control update " ;;
esac
# Interactive starts are announced first, so the pane is ready before the agent draws. A first
# argument that isn't a subcommand is a prompt, which opens a session too.
interactive=1
case "$subcommands" in *" ${1-} "*) interactive=0 ;; esac
for arg in "$@"; do
  case "$arg" in
    --settings) exec "$real" "$@" ;;
    -p|--print|--prompt|-v|--version|-h|--help) interactive=0 ;;
  esac
done
if [ "$interactive" = 1 ] && [ -n "$REPODECK_AGENT_EVENTS" ]; then
  echo "{\"repodeck_agent\":\"$name\"}" >> "$REPODECK_AGENT_EVENTS" 2>/dev/null
  # The agent gets the pane to itself: what was typed here before is cleared, history included.
  [ -t 1 ] && printf '\033[H\033[2J\033[3J'
fi
case "$name" in
  claude) exec "$real" --settings "$REPODECK_AGENT_HOOKS" "$@" ;;
  agy) [ -z "$REPODECK_AGY_SETTINGS" ] || exec "$real" --settings "$REPODECK_AGY_SETTINGS" "$@" ;;
esac
exec "$real" "$@"
"#;

fn user_file_loader(name: &str) -> String {
    format!(
        "if [[ -f \"$REPODECK_USER_ZDOTDIR/{name}\" ]]; then\n  ZDOTDIR=\"$REPODECK_USER_ZDOTDIR\"\n  \
         source \"$ZDOTDIR/{name}\"\n  ZDOTDIR=\"$REPODECK_ZDOTDIR\"\nfi\n"
    )
}

/// Environment that makes zsh load the user's own startup files plus Repodeck's prompt hooks.
/// Other shells get only the events variable and no hooks.
pub fn env(shell_program: &str, events: &Path) -> Vec<(String, String)> {
    let mut env = vec![(EVENTS_VAR.to_string(), events.to_string_lossy().into_owned())];
    let is_zsh = Path::new(shell_program).file_name().is_some_and(|n| n == "zsh");
    if !is_zsh {
        return env;
    }
    let Some(dir) = zsh_dir() else { return env };
    // Started from a pane of another Repodeck, `ZDOTDIR` may still name that one's wrapper
    // files, which would then load themselves without end; it says where the user's own are.
    let user_zdotdir = std::env::var_os("REPODECK_USER_ZDOTDIR")
        .or_else(|| std::env::var_os("ZDOTDIR"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_default();
    env.push(("ZDOTDIR".into(), dir.to_string_lossy().into_owned()));
    env.push(("REPODECK_USER_ZDOTDIR".into(), user_zdotdir.to_string_lossy().into_owned()));
    env
}

/// Writes (or refreshes) the wrapper startup files and returns their directory.
fn zsh_dir() -> Option<PathBuf> {
    let dir = store::data_dir()?.join("shell-integration").join("zsh");
    fs::create_dir_all(&dir).ok()?;
    let files = [
        (".zshenv", ZSHENV.to_string()),
        (".zprofile", user_file_loader(".zprofile")),
        (".zshrc", ZSHRC.to_string()),
        (".zlogin", user_file_loader(".zlogin")),
        (".zlogout", user_file_loader(".zlogout")),
    ];
    for (name, content) in files {
        let path = dir.join(name);
        if fs::read_to_string(&path).ok().as_deref() != Some(content.as_str()) {
            fs::write(&path, content).ok()?;
        }
    }
    write_agent_shims(&dir.with_file_name("bin"))?;
    Some(dir)
}

fn write_agent_shims(dir: &Path) -> Option<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).ok()?;
    for name in SHIMMED {
        let path = dir.join(name);
        if fs::read_to_string(&path).ok().as_deref() != Some(AGENT_SHIM) {
            fs::write(&path, AGENT_SHIM).ok()?;
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).ok()?;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Command, Stdio};

    use super::*;

    #[test]
    fn zsh_loads_user_config_and_reports_prompts() {
        let root = std::env::temp_dir().join(format!("repodeck-zsh-{}", uuid::Uuid::new_v4()));
        let home = root.join("home");
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join(".zshrc"), "export REPODECK_TEST_RC=loaded\n").unwrap();
        // SAFETY: the only test reading this variable; it is set before the data dir is used.
        unsafe { std::env::set_var("REPODECK_DATA_DIR", &root) };
        let events = root.join("events.log");
        fs::write(&events, "").unwrap();
        // A `codex` on the PATH, which the wrapper must hand to `repodeck run-codex`.
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("codex"), "#!/bin/sh\necho real codex\n").unwrap();
        fs::set_permissions(bin.join("codex"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        fs::write(bin.join("claude"), "#!/bin/sh\necho real claude \"$@\"\n").unwrap();
        fs::set_permissions(bin.join("claude"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        fs::write(bin.join("agy"), "#!/bin/sh\necho real agy \"$@\"\n").unwrap();
        fs::set_permissions(bin.join("agy"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        // A script of the user's that starts Claude, as `claude-resume` does.
        fs::write(bin.join("resume"), "#!/bin/sh\nexec claude -r abc\n").unwrap();
        fs::set_permissions(bin.join("resume"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        let mut child = Command::new("/bin/zsh")
            .arg("-i")
            .env_clear()
            .env("HOME", &home)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("REPODECK_AGENT_EVENTS", root.join("agent-events.log"))
            .env("REPODECK_AGENT_HOOKS", "{\"hooks\":{}}")
            .env(EXE_VAR, "/bin/echo")
            .env("REPODECK_AGY_SETTINGS", "{}")
            .env("TERM", "dumb")
            .envs(env("/bin/zsh", &events))
            .env("REPODECK_USER_ZDOTDIR", &home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"echo rc=$REPODECK_TEST_RC\nfalse\ncodex --yolo\nclaude -c\nclaude --version\nclaude mcp list\nclaude fix-it\nresume\nagy -c\nagy models\nexit\n")
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("rc=loaded"), "{stdout:?}");
        let wrapped = format!("run-codex {} --yolo", bin.join("codex").display());
        assert!(stdout.contains(&wrapped), "codex goes through Repodeck: {stdout:?}");
        assert!(
            stdout.contains("real claude --settings {\"hooks\":{}} -c"),
            "claude gets the hooks: {stdout:?}"
        );

        assert!(
            stdout.contains("real claude --settings {\"hooks\":{}} -r abc"),
            "a script's claude gets them too: {stdout:?}"
        );

        assert!(stdout.contains("real agy --settings {} -c\n"), "agy gets its settings: {stdout:?}");

        let announced = fs::read_to_string(root.join("agent-events.log")).unwrap_or_default();
        assert_eq!(
            announced.matches("repodeck_agent").count(),
            4,
            "only the interactive starts: {announced}"
        );
        assert!(announced.contains(r#"{"repodeck_agent":"agy"}"#), "{announced}");

        let log = fs::read_to_string(&events).unwrap();
        assert!(log.lines().any(|l| l.starts_with("S\t") && l.ends_with("\tfalse")), "{log}");
        assert!(log.lines().any(|l| l.starts_with("E\t") && l.contains("\t1\t")), "{log}");
        // Tests running alongside may still be writing event logs under the data dir this test
        // pointed at itself, so a leftover file is not a failure.
        let _ = fs::remove_dir_all(root);
    }
}
