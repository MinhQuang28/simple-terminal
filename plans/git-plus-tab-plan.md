# Plan: gộp Git Plus vào Repodeck — tab "Git"

Ngày: 2026-12-07 · Trạng thái: Phase 1–3 xong, UI theo Git Plus; Phase 4: History xong, còn Stashes

## Bối cảnh

| | Git Plus | Repodeck |
| --- | --- | --- |
| Stack | Swift 6 / SwiftUI, macOS 26 (Liquid Glass) | Rust / egui 0.37 |
| Git | `git` / `gh` / `glab` CLI qua `ProcessRunner` | `git` CLI qua `git_commit::git()` |
| Đã có | Changes/Staged/Conflicts, hunk+line staging, commit box, history graph, stash, rebase, PR, AI commit | Sidebar Source Control: list file + `commit_all` + Push/Pull, diff tab, `GitWatcher` (FSEvents) |

**Kết luận:** không nhúng được SwiftUI vào egui → **port logic + UI sang Rust**, giữ git chạy qua CLI
(giống cả 2 app). Git Plus là nguồn tham chiếu (UI, parser, edge case), không link code.
Tính năng "repository groups" của Git Plus bỏ qua — Repodeck đã có project/repo sidebar.

## Mục tiêu MVP

Mỗi repo có 3 view: **Code | Terminals | Git**. View Git = layout Git Plus:

```
┌──────────────────────────────┬───────────────────────────────────────┐
│ Status card                  │  Diff (file đang chọn)                │
│  main → origin/main  ↑2 ↓0   │  ─ hunk header        [Stage hunk]    │
│  [Push]  (hoặc next action)  │  + added line   (xanh, GitHub colors) │
├──────────────────────────────┤  - removed line (đỏ)                  │
│ [Changes][History][Stashes]  │                                       │
│ filter…                      │                                       │
│ ▾ Conflicts 1                │                                       │
│ ▾ Staged 2         [−all]    │                                       │
│   M src/a.rs  +3 −1     [−]  │                                       │
│ ▾ Changes 5        [+all]    │                                       │
│   A src/b.rs  +20       [+]  │                                       │
├──────────────────────────────┤                                       │
│ Summary (required)  [feat▾]  │                                       │
│ Description                  │                                       │
│ ☐ Amend                      │                                       │
│ [Commit 2 files to main ⌘↩]  │                                       │
│ [Commit & Push        ⌘⇧↩]  │                                       │
└──────────────────────────────┴───────────────────────────────────────┘
  cột trái resize 260–520 (mặc định 320)
```

## Phase 1 — Nền: view thứ 3 (S) ✅

- Đã đổi so với plan ban đầu (KISS): giữ `code_view`, thêm `Repo.git_view: bool` phủ lên view hiện tại;
  `show_code()` / mở tab bất kỳ sẽ tắt `git_view`. Không cần migrate state, socket API giữ nguyên.
- `Action::ShowGit`, lệnh `view.git` (⌘⇧G), palette "Show Git"; phím pane bị bỏ qua trong view Git.
- `ui/git_view/` ban đầu: thẻ trạng thái (branch, ↑↓, số file, nút Pull/Push/Publish) + ô diff trống.
- `ui/chrome.rs:102`: segmented control thêm "Git" (badge số file thay đổi).
- `app_commands.rs` + keymap: `view.git` (đề xuất ⌘⇧G), palette item "Show Git".
- `ui/workspace.rs`: `RepoView::Git => git_view::show(...)`.
- Test: `repo_view` tests + migration state cũ.

## Phase 2 — Git core (Rust, không UI) (M) ✅

Module mới `src/git_plus/` (mỗi file < 200 dòng):

| File | Nội dung | Tham chiếu Git Plus |
| --- | --- | --- |
| `working_tree.rs` | parse `status --porcelain=v2 -z` → staged / unstaged / conflicted + `diff --numstat` (+/−) | `git-status-parser.swift`, `git-service-working-tree.swift` |
| `stage.rs` | stage / unstage / discard file & nhiều file; discard-all → stash trước (undo được) | `git-service-discard-undo.swift` |
| `commit.rs` | commit summary+description, amend, stage-all khi chưa stage gì, undo last commit (`reset --soft HEAD~1`) | `workspace-store-commit.swift` |
| `patch.rs` | build patch cho hunk / dòng → `git apply --cached [-R]` | `patch-builder.swift` |

- Dùng lại `git_commit::git()` (đã có `GIT_TERMINAL_PROMPT=0`); chạy trên thread nền, kết quả về
  qua `Action` như `commit_all` hiện tại. Refresh dựa `GitWatcher` có sẵn.
- `git_commit::commit_all` của sidebar: bỏ cùng panel Source Control ở Phase 3 (không sửa nữa).
- Kết quả: `git_plus::{working_tree, stage, commit, patch}` + runner riêng `git_plus::run` (giữ nguyên
  stdout cho diff, có stdin cho `git apply -`). Discard dùng snapshot byte-exact như Git Plus (không stash).
  9 test pass (parser, numstat, stage/commit/amend/undo, hunk & line staging, discard + undo, unborn branch,
  chặn path ra ngoài repo). Tạm `#[allow(dead_code)]` ở `main.rs` cho tới khi Phase 3 dùng.
- Unit test parser + integration test trên repo tạm (`git init` trong tempdir), port từ
  `Tests/GitPlusTests/{parser,working-tree-and-commit-actions,discard-undo}-tests.swift`.

## Phase 3 — UI tab Git theo style Git Plus (L) ✅

`src/ui/git_view/`:

- `mod.rs` — layout 2 cột, cột trái resize (lưu width vào settings).
- `status_card.rs` — branch → upstream, ↑↓, số thay đổi; next action: *Publish* (chưa upstream),
  *Pull/Push*, diverged → Rebase / Merge / Force push with lease. Dùng lại `git_sync.rs`.
- `file_list.rs` — sections Conflicts / Staged / Changes có count, nút stage luôn hiện (không chỉ
  hover), `+n −m`, multi-select ⌘/⇧-click, Space = stage/unstage, ⌫ = discard (confirm), filter.
- `commit_box.rs` — summary + description, menu prefix Conventional Commit, Amend (cảnh báo nếu
  commit đã push), Commit ⌘↩, Commit & Push ⌘⇧↩; draft giữ theo repo (như `commit_box::message_id`).
- `diff_pane.rs` — dùng lại `diff_view` / `diff_rows`, thêm nút Stage/Unstage/Discard hunk và click
  gutter chọn dòng (⇧ range).
- Toast "Undo" sau commit / discard-all (dùng `ui/toast.rs`).

**Style tokens** — thêm vào `theme.rs` / `ui/design.rs` (không hard-code trong view):
- Status: modified `#9a6700/#d8b64a`, added `#1a7f37/#3fb950`, deleted `#cb2431/#f85149`,
  renamed `#0366d6/#58a6ff`, conflict `#bc4c00/#f0883e`, ahead `#0969da/#58a6ff`, behind = conflict.
- Diff (GitHub Desktop): added line `#e6ffec/#0f3b1d`, gutter `#ccffd8/#0b2e16`, word `#abf2bc/#1f7d39`;
  removed `#ffebe9/#4a1215`, `#ffd7d5/#3a0d10`, `#ffa8a8/#b3232d`; hunk `#eef5ff/#1d2633`.
- Spacing lưới 4pt (2/4/8/12/16/24), radius 6/10/14, panel fill = text 2.5%, header 4.5%.
  (light/dark theo `Theme::is_light()`.)

### Bổ sung vào Phase 3 (duyệt 2026-12-07) ✅

- **Conflicts cơ bản**: section Conflicts, mỗi file "Dùng bản của `<branch hiện tại>`" / "Dùng bản của
  `<branch đến>`" (tên thật, đảo đúng khi rebase), delete/modify → giữ hoặc xoá, mở file; Continue / Abort
  merge · rebase · cherry-pick · revert. (`git_plus/conflict.rs`)
- **Sync**: Fetch, Pull fast-forward / rebase / merge, Force push with lease (sau amend), branch lệch →
  Rebase / Merge / Force push. (mở rộng `git_sync.rs`)
- **Banner lỗi**: giải thích lỗi git thường gặp (push bị từ chối, branch lệch, xác thực, file lock, thiếu
  identity, conflict) + nút sửa một click. (`git_plus/explain.rs`)
- Commit box: thêm co-author từ lịch sử. Diff: bỏ qua whitespace, nhảy giữa thay đổi (⌥⌘↑ / ⌥⌘↓).
- Undo (commit, discard) hiện bằng thanh Undo trong view Git (toast của Repodeck không có nút).

### UI theo Git Plus (2026-12-07)

View Git vẽ lại theo layout Git Plus: thanh công cụ (Changes | History, nút sync tách đôi có menu; icon xoay khi
đang chạy, giữ nguyên chữ), hai panel bo góc (trái kéo rộng 260–520), header section kiểu chữ hoa có badge,
dòng file 2 tầng + chữ trạng thái bên phải (`?`→U, `U`→!), commit box Git Plus (tag trong ô summary, Co-author,
"Stage All & Commit" + chevron), diff Git Plus (1 cột số, dấu −/+, chọn dòng có vạch accent, nút hunk dạng
capsule, thanh chọn dòng nổi), banner lỗi + toast Undo nổi dưới. Icon Lucide (`assets/icons/git/`, ISC) thay SF Symbols.
History: tìm kiếm (`author:`, `path:`, SHA), All / Graph, phân trang 200, file của commit dưới danh sách,
header commit + diff, menu commit (copy, branch/tag, checkout, revert, cherry-pick, reset soft/mixed/hard).
Default commit message: Settings → Git (summary + description), tự điền sau mỗi commit, "Use Default Message"
trong menu tag, Amend lấy message cũ khi message vẫn là mặc định.
Branch: nút branch lớn trên toolbar (lọc / tạo / chuyển, remote → track, menu merge/rebase), dialog "Merge into …"
(merge commit / squash / rebase, xem trước conflict bằng `merge-tree`).
Chưa có: Stashes, Compare with branch, chọn nhiều commit (diff gộp), split diff.

## Phase 5 — sau (chưa làm)

Bỏ hẳn: AI tự tạo commit message (quyết định 2026-12-07).


Activity log, merge dialog có preview, giải conflict từng khối, interactive rebase, sửa message commit bất
kỳ, file history / blame, PR/MR (`gh`/`glab`, xem lại `app_pr.rs`),
word-level diff, split diff, image preview, Fetch/Pull All theo project, ~~message mặc định trong Settings~~ (đã làm: Settings → Git).

## Phase 4 — History & Stashes (M, sau MVP) — History ✅, Stashes chưa

- History: `log` phân trang 200, search (`author:`, `path:`, SHA), commit detail + diff, commit
  graph lanes (port `commit-graph.swift`), menu: revert, reset, checkout, cherry-pick, tag.
- Stashes: list / apply / pop / drop / xem diff.

## Ngoài phạm vi (YAGNI, làm sau nếu cần)

Conflict resolver block-by-block, interactive rebase, PR/MR (`gh`/`glab`), AI commit message,
blame / file history, remotes management, group dashboard.

## Rủi ro

- `code_view` dùng ở nhiều chỗ (socket API, dock, shortcuts) → đổi enum phải giữ hành vi cũ; test kỹ.
- Hunk/line staging dễ sai với CRLF, file mới, "\ No newline at end of file" → port test của Git Plus.
- Hook commit chạy lâu → nút commit phải hiện busy, không chặn UI thread.
- Sidebar Source Control và tab Git cùng thao tác 1 repo → chung 1 nguồn status (`GitWatcher`).

## Thứ tự & ước lượng

P1 (0.5 ngày) → P2 (1–1.5 ngày) → P3 (2–3 ngày) → P4 (2 ngày). Mỗi phase: `cargo build`,
`cargo test`, chạy app kiểm tra thực tế rồi mới sang phase sau.

## Quyết định (2026-12-07)

1. Panel Source Control trên sidebar được thay bằng **một nút mở giao diện Git** (view Git). Phần commit nhanh
   trên sidebar bỏ; `commit_all` chỉ còn dùng nếu nơi khác cần.
2. Stage theo **hunk/dòng nằm trong MVP** (Phase 2 `patch.rs` + Phase 3 `diff_pane.rs`).
3. **Git Plus (Swift) vẫn duy trì song song.** Hai codebase không dùng chung code được, nên cần giữ hành vi
   giống nhau: khi sửa lỗi git ở một bên thì kiểm tra bên kia; test chuyển sang bám theo test Git Plus.

## Gộp view (2026-12-07)

Bỏ view Code: file/diff mở thành tab chung dải với terminal (`Repo::showing_document()`), chỉ còn Terminals | Git.
Explorer / Search / Library thành panel bên phải, ⌘B bật/tắt ở mọi view; sidebar Projects luôn ở bên trái.
Bỏ icon Source Control khỏi activity bar và nhãn theme/font ở status bar.
