# Driving Repodeck from a pane

You are running inside a Repodeck terminal pane. `repodeck` talks to the app that hosts you.
`$REPODECK_PANE` is your own pane's id; commands that take `--pane` default to it.

## See what is open

    repodeck list

One line per pane, tab-separated: repo, repo path, tab title, pane id, kind (shell/claude),
agent status (Working, Done, Your turn, Approve?, Error, or empty).

    repodeck projects                        # project, repo, path, worktree of, tab count, selected
    repodeck tabs [--repo <folder>]          # repo, tab id, title, kind, shown, pane ids
    repodeck status [--pane <id>]            # JSON: status, agent, asked, approval it waits on

`list`, `projects` and `tabs` take `--json` for the same rows as JSON objects.

## Start work beside you

    repodeck split -- npm run dev            # shell to the right running a command; prints its pane id
    repodeck split --down -- cargo test      # same, below
    repodeck split --claude -- "review the diff in src/"   # a second agent with a first prompt
    repodeck claude ~/code/api --task "fix the failing test"  # agent in a new tab of that repo
    repodeck worktree ~/code/api --task "add rate limiting"  # agent in a new worktree of that repo
    repodeck open ~/code/api                 # shell in a new tab; prints its pane id

`split` and `claude --task` start right away and don't move the user's view: a split appears
beside the pane it was made from, a task's tab in its repo's tab list. `open`, and `claude`
without a task, switch the window to the new tab. `worktree` checks out a new branch from the
default branch in a folder beside the repo, opens Claude there, and renames the branch after the
task (e.g. `feat/rate-limiting`); use it for work that shouldn't touch the user's checkout.

## Worktrees

    repodeck worktree list [folder]          # path, branch, main/worktree, open,merged (--json too)
    repodeck worktree new [folder] --branch feat/x   # new worktree with Claude; --shell for a shell
    repodeck worktree new [folder] --task "add rate limiting"  # Claude starts on the task there
    repodeck worktree new [folder] --branch feat/x --no-tab  # no tab: for moving your own tab there
    repodeck worktree open <path>            # show that checkout (adds it to the sidebar if needed)
    repodeck worktree done <path>            # remove it and its branch once merged and clean
    repodeck worktree remove <path> [--delete-branch] [--force]

A new worktree is made in the background beside the main checkout; its tab appears when it is
ready, so poll `worktree list` or `tabs` for it. `remove` refuses uncommitted changes without
`--force`, and `--delete-branch --force` deletes the branch even when unmerged. `done` also
refuses a branch with commits the default branch doesn't contain (a squash-merged branch counts
as such).

Work in the repo's own folder unless the user asks for a worktree or the work really needs a
checkout of its own. Make worktrees only with `repodeck worktree`: the user sees those in the
sidebar. `git worktree add`, `EnterWorktree` and agents isolated in a worktree are turned down
inside Repodeck; don't get around that with a clone, a script or a temporary folder.

When work done elsewhere is merged, bring it into the user's folder too: `git -C <repo> pull
--ff-only`, which keeps their uncommitted edits. If it refuses, leave the folder alone and tell the
user which branch or path holds the code.

To move your own work into a worktree rather than hand it to a new agent: run
`repodeck worktree new --branch <name> --no-tab`, wait for its path in `worktree list`, run
`repodeck tab move <your tab id> --repo <path>` (your tab is the one `tabs` lists with
`$REPODECK_PANE`) so the user finds you under it, then work only there: your shell still starts
in the old checkout, so `cd <path> && …` in every command and use absolute paths for edits.

## Tabs, panes and app commands

    repodeck tab select <tab id>             # show it (switching repo and view as needed)
    repodeck tab rename <tab id> <name>      # empty name hands the title back to its program
    repodeck tab move <tab id> --repo <folder>   # e.g. into a worktree; it shows there
    repodeck tab close <tab id> [--force]    # refuses unsaved edits or a working agent without --force
    repodeck pane close <id> [--force]       # refuses a working agent without --force
    repodeck do <command> [--pane <id>]      # run an app command as its key would
    repodeck commands                        # every command `do` takes

`do` acts on the selected repo and its active tab, like a key press; with `--pane` it first
shows that pane. Examples: `pane.zoom`, `pane.split_right`, `tab.reopen`, `view.git`,
`attention.next`, `tab.new_agent_worktree`.

## Talk to a pane

    repodeck send --pane <id> "yes"          # types the text and presses Return
    repodeck send --pane <id> --no-enter "partial input"
    repodeck send --panes <id>,<id> "run the tests"  # the same text to several panes
    repodeck queue --pane <id> "next task"   # sent when its agent finishes; at once if it is free
    repodeck queue --pane <id> [--list | --clear]
    repodeck layout save <name> [--pane <id>]  # keep this tab's splits and commands
    repodeck layout open <name> [folder]       # open it as a new tab in that repo
    repodeck layout list
    repodeck read --pane <id> --lines 80     # last 80 lines it shows, scrollback included

A split's command runs once; it doesn't run again when the app restarts. The user can ⌘-click a
pane id you print to see that pane.

Text is sent as one line (newlines and tabs become spaces).

## Wait for a worker

    repodeck wait --pane <id>                # blocks until that agent's turn is over
    repodeck wait --pane <id> --timeout 600  # give up after 10 minutes (default 30)

`wait` prints how the turn ended: `Done`, `Your turn` (it asked something), `Approve?` (it is
stopped on a permission prompt the user must answer) or `Error`. In a git repo the next lines say
what the turn changed: `3 files · +40 −12`, then `+added -removed path` per file. It exits 1 on a
timeout or when the pane is gone. Then `read` the pane for the result. An agent you start with `split --claude`,
`claude --task` or `worktree --task` is listed under you in the Agents view, and its finished
turns are yours to read: they aren't sent to the user's inbox while you are running.

## What a worker did and is meant to do

    repodeck turn --pane <id> [--json]       # files its last finished turn changed, with +/- lines
    repodeck status --pane <id>              # JSON with model, context_percent, issues, queued,
                                             # brief and last_turn besides its status
    repodeck brief --pane <id> --goal "Rate-limit the login API"
    repodeck brief --pane <id> --add "Returns 429 after 5 failed tries a minute"
    repodeck brief --pane <id> --send        # sends goal and criteria as its next prompt (queued if busy)
    repodeck brief --check 2                 # tick criterion 2 of your own brief (--uncheck, --remove)
    repodeck brief [--pane <id>] [--json]    # show it: goal, then "1 [x] text" per criterion

A brief gives a worker its goal and acceptance criteria; the user sees its progress in the Agents
overview. Set one before `--send`ing it to an agent you start, and when you are given one, tick
each criterion with `repodeck brief --check <n>` as you meet it. `status` lists health `issues`
(working with no output for 10 minutes, waiting on an answer for 5, context over 80%, a failed
turn, an exited process, a paused queue): look there before waiting on a worker longer.

## Steer agents

    repodeck interrupt --pane <id>           # Esc for an agent (ends its turn, `wait` then returns), Ctrl-C for a shell
    repodeck approve --pane <id> [--deny]    # answer the permission prompt of an agent you started
    repodeck sessions [folder]               # past Claude conversations: id, modified, title
    repodeck resume [folder] [--session <id>]   # reopen one (the latest by default) in a new tab

`approve` only answers agents you started (with `split --claude`, `claude --task` or `worktree
--task`); the user answers everything else. Check `status` first: its `approval` field says
what the agent asks for.

## Files

    repodeck code open <file>[:line[:col]]   # as a tab beside the terminals (or the user's editor)
    repodeck code diff <file>                # its diff against HEAD in a tab
    repodeck code diff [folder]              # opens the Git view

## See the window

    repodeck shot                            # saves a PNG of the window; prints its path
    repodeck shot /tmp/after.png

The picture is of the next frame the window draws, so it needs the window visible (not
minimized or fully covered); otherwise the command fails after 15 seconds.

## Other

    repodeck focus <id>                      # bring a pane to the front
    repodeck notify "Build finished"         # post to the inbox and as a system notification
    repodeck inbox [--json]                  # notices: id, read, pane, label, title, detail
    repodeck inbox read | inbox clear
    repodeck repo add <folder> [--project <name>]   # add a repo (creates the project if needed)
    repodeck project new <name> [--folder <path>]
