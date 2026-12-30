# Repodeck

A native, project-grouped terminal for macOS 12+ built for multi-repo work with AI coding agents.
It groups your repositories into projects, gives each repo its own tabs and split panes, and knows
when the Claude Code session in a pane is working, done, or waiting on you — so you can run several
agents side by side without babysitting each terminal. It drives the agents only through their own
CLI (`claude`), never calls an LLM API itself, and runs as one Rust process.

## Features

### Projects & terminals

- **Projects → repos → tabs → panes** — group related repositories, give each repo its own tabs
  (movable to another repo from the tab's menu), and split any tab into panes (⌘D right, ⇧⌘D
  down, ⇧⌘↩ to zoom one). Closed tabs can be reopened (⌥⌘T), even after a restart.
- **Fast, faithful terminal** — GPU-drawn grid on `alacritty_terminal`, true color, mouse reporting,
  clickable links (⌘-hover the path of an image to see it), in-pane search (⌘F), box-drawing and powerline glyphs drawn as seamless shapes.
  Shift+click or Shift+drag extends a selection, ⌘A selects the whole output, and in a split tab the panes you
  aren't typing in are dimmed (Settings → Terminal).
- **Shell integration** — knows each command's start, end and exit status; long commands report
  when they finish.
- **Program icons** — each tab and sidebar row shows what runs in it (Claude, Codex, Neovim,
  `cargo`, `npm run dev`, …), from Herdr's program table in `assets/icons/programs.json`.
- **Command palette** (⇧⌘K) — fuzzy-run any command or jump to any tab; **quick open** (⌘P)
  fuzzy-finds any file in the repo.
- **Rearrange panes** — ⌃⇧⌘ + arrow swaps the active pane with its neighbour. ⌘T opens a terminal
  in the active pane's folder.
- **New-tab button** — its icon shows what a click opens; the chevron beside it lists Claude Code,
  Codex, Antigravity, OpenCode, a terminal, your presets and layouts. Settings → General sets
  what the button and ⌘T open; a switch in Settings → Agents leaves an agent out of the list.
- **Launch presets** (Settings → Presets & layouts) — commands such as `npm run dev` or `codex` in each repo's
  new-tab menu, run in a terminal or as an agent with status. A terminal preset's command runs
  again when the pane is restored or restarted.
- **Saved layouts** — "Save layout…" in a tab's menu keeps its splits and what each pane runs
  (e.g. dev server | agent / shell); open it again from any repo's **+** menu or the palette, or
  pick it under the repo's "When opened, start" so the repo starts with it. Listed with a thumbnail
  in Settings → Presets & layouts.
- **Dev server links** — when a terminal prints a `localhost` URL and the port is listening, its
  tab shows a `:PORT` chip that opens it in the browser.
- **Search all terminals** (⌥⌘F) — one query over every pane's output, matches grouped by pane;
  Enter jumps to the line.
- **Rebindable keys** (Settings → Keyboard shortcuts) — click a command's keys and press the new ones, remove
  them or go back to the default; changes apply at once, and menus and the palette show the keys you
  bound. They are kept in `keys.json` in the data folder, which you can also edit by hand (read at
  startup), e.g. `{"tab.new": "ctrl+t", "tab.reopen": null}`; command names and defaults are in
  `src/keymap.rs`.
- **Code view** (⌃` switches between it and the terminals) — each repo's files and diffs open in their own
  VS Code-style view, an explorer beside file tabs and a breadcrumb, never mixed in with the
  terminal and agent tabs, with [vscode-icons](https://github.com/vscode-icons/vscode-icons) file
  and folder icons. Each view remembers its own active tab. There a VS Code-style sidebar
  takes the project sidebar's place — Files, Search (⇧⌘F, with match case, whole word and regex),
  Changes and Library — and ⌘B toggles it. The terminals keep the project sidebar alone. ⌘J opens
  a terminal panel under the editor, VS Code-style, showing the repo's terminal tabs; its bar drags.
- **Built-in viewer** — for reading and light edits: syntax highlighting in VS Code's Dark+ colours (Light+ on light themes), find (⌘F), go to line (⌘L),
  optional word wrap — and a rendered **Markdown preview**. Real editing goes to VS Code: ⌘⏎ opens
  the file there at the cursor, and ⌘-clicked `file:line` paths in a terminal open there too (any
  other editor command can be set in Settings → Editor). Gitignored files are hidden; the ⊘
  button in the top bar lists them too, muted.
- **Paste images** straight into a pane; they are saved to a temp file whose path is typed for you, with a thumbnail above the prompt until you send it (click to open). Files copied in Finder or dropped on a pane paste their full path, images among them with a thumbnail too.
- **Attach files** (⌘U) — the paperclip in the status bar of an agent's pane, or a right-click there,
  opens a file dialog; *Attach to chat* on a file in the Files panel does it without one. The paths
  go into the prompt where you are writing, as if dropped there, and agents keep running meanwhile.
- **Files in a chat** — once there are some, the paperclip counts the files attached to the active pane's
  Claude conversation (pasted images, dropped files, `@` mentions) and lists them, newest first: hover
  an image to see it large, click a file to open it.
- **Images in a reply** — when an agent finishes and names image files (a screenshot of the UI it
  changed, say), they show in a strip above the prompt: hover one to see it large with its size, click
  to open it, × to hide them. Your next prompt clears the strip.
- **Finder integration** — drop folders on the sidebar, or use Finder's Services menu
  ("New Repodeck Terminal at Folder").
- 21 built-in themes (Repodeck Dark, Warp Dark, Warp Black, Slate Bright, One Dark, Dracula, Catppuccin, Tokyo Night, Nord,
  Gruvbox, Paper Light, Mist Light, GitHub Light…); any installed monospace font for the terminal, and the macOS
  interface font (SF Pro) or any installed font, at its own size, for the interface.

### Coding agents

- **Agents overview** (⇧⌘A, or ⊞ in the Agents list) — every agent on one sheet: status and for
  how long, task, model, context use and where it runs, the ones needing you first; approvals can
  be answered from it. Health checks flag an agent working with no output for 10 minutes,
  waiting on you for 5, past 80% context, a failed turn, an exited process or a paused queue —
  also as a **!** on its sidebar row. The **Repos** tab shows each repo's changes, pull request
  and CI, agents and dev servers.
- **What each turn changed** — when an agent finishes, the files it changed with lines added
  and removed ("Last turn" in the overview or the palette); a click opens the diff.
- **Task brief** ("Task brief…" in an agent tab's menu) — a goal and acceptance criteria kept
  with the agent, sent to it as a prompt and ticked off as they are met.
- **Agent permissions** (repo menu) — the allow, ask and deny rules and mode from the user's and
  the project's Claude Code settings, each file a click away.
- **Prompt queue** (⌥⌘↩, or "Queue prompts…" in a tab's menu) — line up prompts for an agent; each
  is sent when it reports Done, the tab shows how many wait, and the queue pauses if the agent
  stops on an error or asks for approval.
- **Send to several agents** (⇧⌘B) — one prompt to the agents you tick; busy ones get it queued.
- **Status from any terminal tab** — Repodeck speaks OSC 7501, the Program Status Protocol, so
  `claude` typed into an ordinary terminal tab (Claude Code 2.1.295+) shows Working, Done or
  Approve? too, without hooks; so does any other program that reports it. Codex doesn't speak
  it yet, so in zsh tabs `codex` is wrapped to start through `repodeck run-codex` and gets the
  same hook-driven status as an agent tab.
- **Agent status at a glance** — each agent pane shows *Working*, *Done*, *Your turn*, *Approve?*
  or *Error*, read from the agent's own lifecycle hooks, injected per launch so no global config
  is edited: Claude Code through `claude --settings`, Codex through `-c hooks.…` overrides
  (pre-trusted via `codex app-server`, so no review screen), OpenCode through a terminal UI plugin
  named in the pane's `OPENCODE_CLI_CONFIG_CONTENT`, so an `opencode` typed into a terminal tab
  reports as well.
- **Tabs named after the work** — a tab takes Claude's own summary of the task, and when the
  agent leaves that stale across a turn, the prompt the turn answered.
- **Agents list** — the *Agents* button at the foot of the sidebar shows how many run and whether
  one works or needs you, and opens the list across projects, the ones waiting on you first; pin
  tabs to the top. A folded project still shows a busy dot and the
  most pressing status inside it.
- **Peek** — right-click a tab (or *Peek* in the inbox) to watch its pane live over the current
  tab without switching; *Go to* switches there. ⌘-click a pane id printed in a terminal (by
  `repodeck split` or `repodeck list`) to peek at that pane.
- **Settle tabs** ("Hide until it needs you" in a tab's menu) — put a tab away from the sidebar
  while it keeps running; it comes back when
  its agent needs you.
- **Inbox & notifications** — a bell lists every agent that finished or needs you, with what it
  said; allow or deny
  permission prompts without switching panes, also from the system notification when it shows the
  whole request (anything longer opens the pane); a click on a notification goes to its pane; ⌃⌘N jumps to the next pane needing attention.
- **Quick replies** — when an agent you aren't watching ends its turn with a question, the foot of
  the sidebar shows it, the longest waiting first (+2 moves on to the next one): answer *Yes*
  (⌃⌘Y; *Có* to a question in Vietnamese), yes with the work committed and pushed to the branch
  the agent is on, or open the session. A button sends exactly what it says. A choice, a question
  too long to show whole and a prompt with an unsent draft can only be opened, and pushing is never
  offered on `main`, `master` or `production`. A question you saw and left unanswered comes back
  after a minute. Settings → Notifications turns it off.
- **Subscription usage** — a gauge in the top bar opens a card with your Pro/Max **session and
  weekly limits** (per-model weekly limits too), how much is left, when each resets, whether it lasts until
  then at the pace so far (the mark on each bar is an even pace), and the active
  pane's context-window use, taken from Claude Code's own status line JSON. Your own `statusLine`
  command keeps working.
- **Resume past conversations** — the clock button lists the repo's Claude sessions; pick one to
  resume it in a new tab. Restarted agent panes resume where they left off.
- **Prompt library** — reusable prompts, plus the skills (yours, the repo's and installed
  plugins', with what each does and a filter) and MCP servers available in the repo; "Use" types a
  skill's command into the agent.
- **Compare two agents** (repo menu or palette) — give one task to two agents (Claude twice, or a
  launch preset such as Codex), each in a worktree of its own from the same commit; "Comparison
  results" shows what each changed and both diffs side by side. Keeping one deletes the other's
  worktree and branch, after asking.
- **Diff review** — view a file's changes, comment on lines, and send the diff with your notes to Claude.

### Git & GitHub

- **Merge dialog** — in the Git view, the branch button's *Merge into…* fetches first and says what a
  branch brings and which files would conflict. A branch you haven't pulled is merged from the
  remote, and the current one is brought up to its remote before the merge.
- **Fetches by itself** every five minutes while Repodeck is in front, so the ↓ counts and "Pull 8"
  know of commits pushed meanwhile. It only moves remote-tracking branches, prunes nothing and never
  asks for a password.
- **Branch and change count** per repo in the sidebar and status bar, refreshed on file changes.
- **Switch branches** from the branch chip in the top bar, or start a new one from the current
  commit; it warns when an agent is mid-turn in that repo.
- **Worktrees** — "New Claude session in worktree" (⌘⌥⇧T) checks out a new branch from the
  default branch (`origin/HEAD`, else `main`/`master`) in a folder beside the repo and opens
  Claude there. The branch starts as `wt-…` and is renamed after Claude's first prompt (e.g.
  `fix/login-timeout`, suggested by Claude Haiku). "New worktree on a branch…" takes a name or an
  existing branch instead. Gitignored files matched by `.worktreeinclude` are copied over, your
  setup command runs in a shell tab beside Claude, and the repo's Claude history is copied so its
  conversations can be resumed there. Remove it (and its merged branch) when done. Claude in a pane
  can't make worktrees of its own (`git worktree add`, isolated agents): it is told to work in the
  repo's folder or use `repodeck worktree`, so nothing is built where you don't see it. Any other
  worktree on disk, made in a temporary folder or while Repodeck was closed too, gets its row in the
  sidebar, until you take it out.
- **Pull from the status bar** — when the remote has commits the folder lacks, a "Pull 8" button
  beside the branch fetches them.
- **Pull requests** — see the branch's PR and CI state (via `gh`), open a new PR, or hand a failed
  CI job's log to Claude.
- **Commit from the Changes panel** — type a message and commit every change in the repo.

### Scripting

Run `repodeck` inside any pane to talk to the app:

```sh
repodeck notify "Build finished"   # post to the inbox (and a system notification)
repodeck open ~/code/api           # open a folder in a new terminal tab
repodeck claude ~/code/api         # open a folder in a new Claude tab
repodeck focus "$REPODECK_PANE"    # bring a pane to the front
repodeck list                      # every pane: repo, path, tab, id, kind, agent status
repodeck split -- npm run dev      # shell beside this pane running a command; prints its id
repodeck split --claude -- "review src/"   # a second agent with a first prompt
repodeck send --panes <id>,<id> "run the tests"   # same prompt to several panes
repodeck queue --pane <id> "then update the docs" # sent when the agent is next done
repodeck layout save "Dev trio"    # keep this tab's splits and commands; `layout open <name>`
repodeck wait --pane <id>          # until its turn ends; then how, and the files it changed
repodeck turn --pane <id>          # files its last turn changed, +/- lines each
repodeck brief --pane <id> --goal "…"   # then --add "…" per criterion, then --send
repodeck brief --check 1           # an agent ticks a criterion of its own brief
repodeck claude . --task "fix the failing test"
repodeck worktree . --task "add rate limiting"   # same, in a new worktree and branch
repodeck send --pane <id> "yes"    # type into a pane and press Return
repodeck read --pane <id> --lines 80       # what a pane shows, scrollback included
repodeck wait --pane <id>          # block until that agent's turn is over; prints how it ended
repodeck shot [file.png]           # save a picture of the window; prints its path
repodeck projects | tabs | status  # what is open, as tab-separated lines or --json
repodeck worktree list|new|open|done|remove   # manage a repo's worktrees
repodeck tab select|rename|move|close <tab id>
repodeck do pane.zoom              # any app command by name; `repodeck commands` lists them
repodeck interrupt|approve --pane <id>        # stop an agent, answer one you started
repodeck sessions | resume         # list and reopen past Claude conversations
repodeck code open src/main.rs:42  # open a file (or `code diff`) in the Code view
repodeck inbox [read|clear]        # read the inbox
repodeck --skill                   # the guide for agents driving Repodeck, every option included
```

`open` and `claude` print the new pane's id. An agent started by another agent this way is
listed under it in the Agents list, and its finished turns go to that agent rather than to your
inbox.

On first launch Repodeck adds a small `repodeck` skill to `~/.claude/skills` (when Claude Code
is set up) that points Claude at `repodeck --skill`, so agents in a pane know they can drive the
app. It is refreshed with new versions; delete the folder and it stays gone.

Programs can also raise notifications with the OSC 9 / OSC 777 escape sequences.

## Requirements

- macOS 12 (Monterey) or later.
- [Claude Code](https://code.claude.com) (`claude`) on your `PATH` for agent tabs; set the agent
  command to `codex` or `opencode` (2.5 or later) to use those instead; usage and history stay
  Claude-only. Plain terminal tabs work without any.
- Optional: `git` for repo status and worktrees, [`gh`](https://cli.github.com) (logged in) for
  pull request and CI status.

## Install

> **Note for testers:** Repodeck is currently signed with a **local (non-notarized) certificate**
> — there is no Apple Developer ID behind it yet — so macOS will block the app on first launch.
> That warning is expected; the steps below get past it. If you'd rather not trust a pre-built
> binary, build from source instead (no Gatekeeper steps needed).

### Option 1 — Download the pre-built app (3 steps)

**Step 1 — Install.** Download `Repodeck.zip` from the
[latest release](https://github.com/MinhQuang28/simple-terminal/releases), unzip it, and drag
`Repodeck.app` into your **Applications** folder.

**Step 2 — Unblock.** Clear the Gatekeeper quarantine flag (one-time; a downloaded,
non-notarized app won't open without it):

```sh
xattr -dr com.apple.quarantine /Applications/Repodeck.app
```

Not comfortable with Terminal? Instead: double-click the app once (macOS blocks it), then
System Settings → Privacy & Security → scroll down → **Open Anyway** → open the app again.

**Step 3 — Open.** Launch Repodeck from Applications, click **+** (New project) in the sidebar and add a
repo folder, and open a terminal (⌘T) or a Claude session (⇧⌘T). macOS asks for notification
permission the first time an agent finishes, and for folder access when a program in a pane first
touches Desktop, Documents or Downloads.

### Option 2 — Build from source

Requires a recent stable Rust toolchain (edition 2024) and
[`cargo-bundle`](https://github.com/burtonageo/cargo-bundle) (`cargo install cargo-bundle`).

```sh
# One-time per machine: a stable signing identity so macOS privacy grants survive every
# rebuild (otherwise folder access is asked for again after each build).
script/setup-signing-cert.sh

# Build and sign target/release/bundle/osx/Repodeck.app
script/build-app.sh

# Or build and replace /Applications/Repodeck.app
script/build-app.sh --install
```

> **Check the signature before trusting a rebuild:** `build-app.sh` looks for the
> **"Repodeck Local Signing"** identity in the login keychain and prints
> `==> signing with stable local identity (…)` when it uses it. If it prints
> `==> ad-hoc signing` instead, the cert is missing on this machine — run
> `script/setup-signing-cert.sh` once and rebuild. Set `DEVELOPER_ID_APP` to sign with a real
> Developer ID instead. Verify what an installed build is signed with:
> `codesign -dvv /Applications/Repodeck.app 2>&1 | grep Authority`.

For a quick unbundled run while developing: `cargo run`.

To compare drawing cost between builds, start the app with `REPODECK_BENCH=/path/to/bench.jsonl`:
once a second it appends window frames, terminal paints, terminal rows laid out and the time the
UI pass took. Run the same workload against each build, with the window visible.

## Usage

| Shortcut | Action                       | Shortcut | Action                     |
| -------- | ---------------------------- | -------- | -------------------------- |
| ⌘T       | New terminal                 | ⌘D       | Split pane right           |
| ⇧⌘T      | New Claude session           | ⇧⌘D      | Split pane down            |
| ⇧⌘K      | Command palette              | ⇧⌘↩      | Zoom pane                  |
| ⌘F       | Find in terminal / file      | ⌥⌘←↑→↓   | Focus neighbouring pane    |
| ⌘P       | Open file in the repo        | ⌘L       | Go to line (editor)        |
| ⇧⌘[ ⇧⌘]  | Previous / next tab          | ⌘W       | Close pane                 |
| ⌥⌘T      | Reopen closed tab            | ⇧⌘W      | Close tab                  |
| ⌃⌘N      | Next pane needing attention  | ⌘B       | Toggle Code sidebar        |
| ⌘,       | Settings                     | ⌘K       | Clear terminal             |
| ⌃`       | Switch code / terminals      | ⌘1…⌘9    | Select tab 1…9             |
| ⌘J       | Terminal panel under editor  | ⌘↑ ⌘↓    | Previous / next prompt     |
| ⌥⌘↩      | Queue a prompt for the agent | ⇧⌘B      | Send a prompt to agents    |
| ⌥⌘F      | Search all terminals         | ⇧⌘A      | Agents overview            |
| ⇧⌘I      | Notifications                | ⌃⌘Y      | Say yes in the sidebar     |
| ⌘U       | Attach files to the chat     |          |                            |

In the Code view (rebindable under Editor in Settings → Keyboard shortcuts):

| Shortcut     | Action                                  | Shortcut     | Action                             |
| ------------ | --------------------------------------- | ------------ | ---------------------------------- |
| ⌘⏎           | Open in VS Code at the cursor           | ⌥⇧F          | Format (rustfmt, prettier, gofmt, ruff/black) |
| F12, ⌘Click  | Go to definition                        | ⌥F12         | Peek definition                    |
| ⇧⌘P, F1      | Command palette                         | ⌃G           | Go to line                         |
| ⇧⌘F          | Search in files                         | ⌘\\           | Split editor                       |
| ⌘B           | Toggle the sidebar                      |              |                                    |

Go to definition has no language server: it finds lines that declare the name (`fn`, `struct`,
`class`, `function`, `def`, `func`, `const x =`…) across the repo, the open file first.

**Settings** (⌘,) covers appearance (theme, ANSI palette), typography (terminal font and size,
a separate interface font and size, line height), notifications (on/off, sound, whether
macOS allows them, and quick replies), terminal
behaviour (shell, cursor, scrollback, Option as Meta, copy on select), the editor (word wrap, an
external editor for ⌘-clicked paths) and the agents: which one is the default, and for each the
commands that start and restore its sessions. Claude also has its account (whether API key variables are hidden from it so it uses your
subscription) and its renderer (**Classic**, the default, where Claude writes into the pane's
scrollback so it scrolls smoothly, is searchable, and stays after Claude exits, or **Fullscreen**,
where Claude scrolls its own transcript a line at a time). With the Classic renderer, **Prompt at
the bottom** (on by default) draws the pane's content against its bottom edge, so Claude's prompt
box stays put while the conversation above it grows. The search box in the left column finds any
setting by name and scrolls to it.

Per repo, a **setup command** runs in each new worktree, and a `.worktreeinclude` file at the repo
root picks gitignored files to copy into new worktrees, in `.gitignore` syntax (`.env*`,
`!.env.example`, `secrets/**/*.json`). Only files Git ignores are copied, never over existing
ones; ignored folders no pattern points into, like `node_modules/`, aren't scanned.

## Development

```sh
# Run the test suite
cargo test

# Lint and format
cargo clippy --all-targets
cargo fmt

# Regenerate the app icon (macos/AppIcon.icns)
swift script/make-icon.swift

# Package a release: build + zip + sha256 (local only)
script/package-release.sh

# Same, and publish the GitHub release + upload the zip
script/package-release.sh --publish
```

### Project layout

| Path                           | Purpose                                                          |
| ------------------------------ | ---------------------------------------------------------------- |
| `src/terminal/`                | Terminal panes: PTY session, rendering, input, search, scrolling |
| `src/ui/`                      | Sidebar, tab bar, inbox, palette, settings and other UI          |
| `src/editor/`                  | File editor and Markdown preview                                 |
| `src/agent_events.rs`          | Hook event parsing and agent status                              |
| `src/agent_question.rs`        | The question a reply ends with, and short answers to it          |
| `src/agent_launch.rs`          | Per-agent hook injection (Claude, Codex, OpenCode)               |
| `src/new_tab.rs`               | What a new tab can open, and the agents known by name            |
| `src/codex_launch.rs`          | `repodeck run-codex`: starts Codex with pre-trusted hooks        |
| `src/claude_status_line.rs`    | Subscription limits from Claude Code's status line               |
| `src/chat_files.rs`            | Files attached to a Claude conversation, from its transcript     |
| `src/claude_history.rs`        | Past Claude conversations per repo                               |
| `src/worktree.rs`              | Git worktree creation and removal                                |
| `src/worktree_guard.rs`        | Turns down worktrees Claude makes outside Repodeck               |
| `src/worktree_include.rs`      | Copying `.worktreeinclude` matches into a new worktree           |
| `src/worktree_branch_name.rs`  | Temporary worktree branches and naming them after the task       |
| `src/socket_api.rs`            | The `repodeck` CLI's socket                                      |
| `macos/`                       | Info.plist extensions, entitlements, app icon                    |
| `script/build-app.sh`          | Bundle, sign, and optionally install the `.app`                  |
| `script/setup-signing-cert.sh` | Create the stable local signing certificate                      |
| `script/package-release.sh`    | Build, zip, hash, and (optionally) publish a release             |
| `script/make-icon.swift`       | Draw the app icon                                                |

## License

Repodeck is **source-available** under the [PolyForm Noncommercial License 1.0.0](LICENSE.md):

- ✅ Free for **personal, noncommercial use** — install it, read the source, modify it, build it yourself, share it for free.
- ❌ **Commercial use is not permitted** — you may not copy this source into your own product, sell it, charge for access to it, or otherwise use it for commercial purposes without a separate license from the author.

Copyright © Ha Minh Quang.

Program icons and the program table in `assets/icons/` come from Herdr (Apache-2.0), Simple Icons,
Lucide and LobeHub under their own licenses;
see [assets/icons/LICENSES.md](assets/icons/LICENSES.md).
