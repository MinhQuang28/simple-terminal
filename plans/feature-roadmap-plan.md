# Kế hoạch 8 tính năng mới cho Repodeck

Ngày: 2026-12-02. Phạm vi: 8 tính năng đã gợi ý, làm theo 4 đợt. Mỗi đợt tự đứng được: build sạch, test qua, cài dùng được.

Yêu cầu chung của chủ dự án: **UI rõ ràng, hiện đại**.

## 0. Nguyên tắc chung

### UI

- Chỉ dùng token trong `src/ui/design.rs`: bo góc 12 / 6 / 4, thang chữ `TEXT_*`, `hairline`, `surface_frame`, `popup`, `kbd`, `empty_state`. Không thêm màu mới: nhấn bằng accent của theme, trạng thái bằng màu trong `ui/agent_status.rs`, nguy hiểm bằng `danger`.
- Mỗi bề mặt một hành động chính. Trạng thái hiện bằng chip nhỏ (chữ `TEXT_MICRO`, bo 4), không bằng câu chữ dài.
- Popover thay cho hộp thoại khi chỉ cần 1–2 thao tác; hộp thoại chỉ khi phải nhập nhiều.
- Mọi lệnh mới đều có: mục trong command palette, dòng trong Settings → Keyboard (`keymap.rs` + `keymap_labels.rs`), tooltip kèm phím.
- Trạng thái rỗng: một dòng mô tả + phím tắt để bắt đầu.
- Chuyển động: `animate_bool_responsive`, không tự viết animation.
- Trang cài đặt mới dùng `card` / `row` / `section_label` trong `ui/settings/controls.rs`.

### Code

- File dưới ~200 dòng, tên kebab/snake mô tả rõ; test tách file `*_tests.rs` như hiện có.
- Không thêm dependency nếu công cụ hệ thống làm được (`curl`, `ditto`, `codesign`).
- Dữ liệu mới trong `model.rs` luôn `#[serde(default, skip_serializing_if = …)]` để `state.json` cũ vẫn đọc được.

### Kiểm tra

- Logic: unit test. UI: test headless `ctx.run_ui` (mẫu: `ui/settings/keyboard_tests.rs`).
- Xem thật: chạy bản riêng với `REPODECK_DATA_DIR=/tmp/claude-501/<tên ngắn>` (đường dẫn dài làm socket lỗi `SUN_LEN`), điều khiển bằng `repodeck do …`, chụp bằng `repodeck shot <file>`.
- Không giả lập phím bằng System Events/CGEvent: quyền đã bị từ chối, và cửa sổ thử cướp focus của người dùng.

## 1. Thứ tự làm

| Đợt | Tính năng | Cỡ | Lý do xếp ở đây |
|---|---|---|---|
| A | 8. Hoàn thiện trang Keyboard | M | Các đợt sau thêm lệnh mới, cần nền gán phím đầy đủ trước |
| A | 1. Hàng đợi prompt | S | Dùng sự kiện trạng thái đã có |
| A | 4. Gửi prompt tới nhiều pane | S | Chung hàm gửi với hàng đợi |
| B | 6. Nhận diện cổng dev server | M | Độc lập, chỉ đụng terminal |
| B | 7. Tìm trong mọi pane | M | Mở rộng `terminal/find.rs` |
| C | 5. Bố cục lưu sẵn | M | Đụng `model.rs`, `pane_layout.rs` |
| C | 2. Code và terminal cạnh nhau | L | Đụng layout, focus, phạm vi phím; rủi ro cao nhất |
| D | 3. Tự cập nhật | M | Phụ thuộc quyết định về ký app và quy trình release |

## 2. Chi tiết từng tính năng

### 8. Hoàn thiện trang Keyboard (đợt A)

Mục tiêu: mọi phím của app đều đổi được, một lệnh có nhiều phím, trùng phím thấy ngay.

- **Nhiều phím một lệnh.** Mỗi phím là một chip có nút ×; chip `+` cuối hàng để ghi thêm. `Change` thêm `Add(key)` và `RemoveOne(key)`; `Set` bỏ.
- **Đưa phím cố định vào keymap:**
  - `terminal.clear` (⌘K, đang ở `terminal/view.rs:220`).
  - `find.open` (⌘F, đang ở `terminal/find.rs:36` và `editor/view.rs:105`).
  - `editor.go_to_line`: gộp ⌘L cố định trong `editor/view.rs` vào lệnh đã có (mặc định `ctrl+g`, `cmd+l`).
  - `tab.select_1` … `tab.select_9` (mặc định `cmd+N`, `ctrl+N`), thay vòng lặp cứng trong `app_shortcuts.rs`.
  - `terminal.prompt_up` / `terminal.prompt_down` (⌘↑ / ⌘↓).
- **Menu macOS theo keymap.** `app_menu.rs` đặt phím của "Settings…" từ `settings.open`, cập nhật lại khi keymap đổi.
- **Cảnh báo.** Trùng phím cùng phạm vi: ghi chú màu `danger`. Tổ hợp macOS giữ (⌘`, ⌘Tab, ⌘Space, ⌘Q, ⌘H, ⌘M): từ chối khi ghi, hiện một dòng giải thích dưới chip.
- File: `keymap.rs`, `keymap_edit.rs`, `keymap_labels.rs`, `ui/settings/keyboard.rs` (tách `keyboard_row.rs` cho chip), `app_shortcuts.rs`, `app_menu.rs`, `terminal/view.rs`, `terminal/find.rs`, `editor/view.rs`.
- Test: thêm/bỏ từng phím ghi đúng `keys.json`; `tab.select_N` chọn đúng tab; tổ hợp bị giữ bị từ chối.

### 1. Hàng đợi prompt cho agent (đợt A)

Mục tiêu: gõ sẵn việc kế tiếp; app tự gửi khi agent xong việc hiện tại.

- **Model.** `Pane.queue: Vec<String>`, lưu trong `state.json` nên còn sau khi khởi động lại.
- **Kích hoạt.** Trong `app_notices::deliver`, khi nhận `Report::Status { status: Done }` cho pane có hàng đợi: lấy phần tử đầu, gửi bằng hàm chung `send_prompt(pane, text)` (tách từ `socket_commands::send`: `session.paste` + Enter).
- **Dừng an toàn.** Chỉ gửi khi `Done`. Gặp `Error`, `NeedsApproval`, `NeedsInput` thì giữ nguyên hàng đợi và hiện chip "Paused". Mỗi lần `Done` chỉ gửi một prompt.
- **UI.**
  - Lệnh `agent.queue_prompt` (mặc định `cmd+alt+enter`) mở ô soạn nổi ở đáy pane agent: một ô nhập nhiều dòng, Enter để xếp hàng, Esc đóng.
  - Chip "Queue 2" trên thanh đầu pane; bấm mở popover liệt kê từng prompt (một dòng, cắt bằng …) với nút × và kéo đổi thứ tự.
  - Sidebar: số nhỏ cạnh chấm trạng thái của agent.
- **CLI.** `repodeck queue --pane <id> "text"`, `repodeck queue --pane <id> --list | --clear`.
- File mới: `prompt_queue.rs` (logic), `ui/queue_popover.rs`, `ui/queue_composer.rs`. Sửa: `model.rs`, `app_notices.rs`, `socket_commands.rs`, `cli.rs`, `ui/pane_chrome.rs`, `ui/agents_list.rs`.
- Test: `Done` gửi đúng một prompt theo thứ tự; `Error` không gửi; hàng đợi qua được serialize.

### 4. Gửi một prompt tới nhiều pane (đợt A)

- **UI.** Lệnh `agent.broadcast` mở hộp thoại: ô nhập ở trên; dưới là danh sách pane nhóm theo repo, mỗi dòng có checkbox, icon chương trình, tên tab, chấm trạng thái. Chip chọn nhanh: "Agents in this repo", "All idle agents", "None". Nút chính: "Send to 3 panes".
- **An toàn.** Mặc định chỉ tick agent đang `Done`/`Idle`; pane đang `Working` hiện mờ kèm lựa chọn "Queue instead" (dùng tính năng 1).
- **CLI.** `repodeck send --panes a,b,c "text"`.
- File mới: `ui/broadcast_dialog.rs`. Sửa: `ui/dialogs.rs`, `app_commands.rs`, `keymap.rs`, `cli.rs`.
- Test: chọn nhanh ra đúng tập pane; pane chưa chạy bị bỏ qua và được báo lại.

### 6. Nhận diện cổng dev server (đợt B)

- **Phát hiện.** Quét các dòng mới của pane tìm `http(s)://localhost:PORT`, `127.0.0.1:PORT`, `0.0.0.0:PORT`, `[::1]:PORT`; dùng lại bộ tách URL của `terminal/links.rs`. Quét có giãn nhịp (tối đa vài lần mỗi giây), chỉ trên dòng mới.
- **Trạng thái.** `TerminalSession.dev_urls` (tối đa 3, mới nhất trước, không trùng). Xoá khi tiến trình thoát hoặc khi clear. Luồng nền thử kết nối TCP mỗi vài giây; cổng hết nghe thì chip mờ đi.
- **UI.** Chip `:3000` trên tab và thanh đầu pane, có chấm xanh khi cổng đang nghe. Bấm: mở trình duyệt mặc định. Chuột phải: Copy URL. Sidebar: chip ở dòng repo có server đang chạy.
- File mới: `terminal/dev_urls.rs`, `port_probe.rs`. Sửa: `terminal/session.rs`, `ui/tab_bar.rs`, `ui/pane_chrome.rs`, `ui/sidebar_rows.rs`.
- Test: tách đúng URL từ output thật của Vite, Next.js, `cargo run`, `python -m http.server`; không bắt URL ngoài máy.

### 7. Tìm trong scrollback của mọi pane (đợt B)

- **UI.** Hộp tìm của terminal thêm công tắc "This pane | All panes". Ở "All panes" hiện bảng kết quả kiểu palette: nhóm theo repo → tab → pane, mỗi dòng là dòng terminal có phần khớp tô sáng, kèm số kết quả mỗi nhóm. ↑↓ di chuyển, Enter nhảy tới pane và cuộn đúng dòng. Lệnh `search.terminals` (mặc định `cmd+alt+f`).
- **Thực hiện.** Luồng nền có huỷ (mẫu `text_search_runner.rs`); mỗi pane dùng `RegexSearch` + `search_next` như `terminal/find.rs`, khoá bằng `try_lock`, tối đa 200 kết quả mỗi pane. Nhảy tới kết quả bằng cách đặt truy vấn và điểm khớp vào trạng thái find của pane đó.
- **Giới hạn nêu rõ trên UI.** Pane chưa khởi động không có scrollback: ghi "2 panes not started" cuối bảng.
- File mới: `terminal_search.rs`, `terminal_search_runner.rs`, `ui/terminal_search_panel.rs`. Sửa: `terminal/find.rs`, `find_box.rs`, `app_commands.rs`.
- Test: khớp qua nhiều pane, đúng thứ tự; huỷ giữa chừng; giới hạn 200.

### 5. Bố cục lưu sẵn (đợt C)

- **Model.** `Settings.layouts: Vec<LayoutPreset { name, root }>`; `root` là cây `Split { dir, ratios, children } | Leaf { kind, command }`, chuyển đổi hai chiều với `PaneLayout` + `Pane`. `Repo.startup_layout: Option<String>`.
- **Lưu.** Lệnh "Save tab as layout…" chụp cây chia pane của tab đang mở; mỗi lá lấy `kind` và `command` (nếu pane mở từ preset), còn lại là shell trống.
- **Dùng.** Menu `+` của repo có mục "Layouts"; "Opening a repository starts" thêm lựa chọn layout mặc định theo repo.
- **UI.** Settings → Agents thêm thẻ "Layouts": mỗi layout một dòng gồm hình thu nhỏ vẽ từ cây (các ô bo góc, ô agent tô accent), tên, số pane, nút sửa lệnh từng ô và xoá.
- File mới: `layout_preset.rs`, `ui/settings/layouts.rs`, `ui/layout_thumbnail.rs`. Sửa: `model.rs`, `pane_layout.rs`, `app_panes.rs`, `ui/new_tab_menu.rs`.
- Test: cây → preset → cây giữ nguyên tỉ lệ và thứ tự; áp preset tạo đúng số pane và lệnh.

### 2. Code và terminal cạnh nhau (đợt C)

- **Thiết kế.** Kiểu VS Code: trong Code view có một khay terminal neo ở đáy (mặc định) hoặc bên phải, kéo đổi kích thước. Khay hiện tab terminal đang "đỗ" (`Repo.parked_tab`) với đủ bố cục pane của nó.
- **Model.** `Repo.dock: Option<Dock { side, fraction }>`; `Settings.dock_side`.
- **Phím.** `view.dock` (mặc định `cmd+j`) bật/tắt khay; ⌃` giữ nguyên là chuyển hẳn view. Khi khay có focus, phím pane (`pane.*`) hoạt động; khi editor có focus, phím `editor.*` hoạt động. `CODE_TAKES` trong `app_shortcuts.rs` đổi từ "đang ở Code view" sang "focus đang ở editor".
- **UI.** Thanh mảnh trên khay: tên tab terminal, nút đổi vị trí đáy/phải, nút phóng to thành view Terminals, nút đóng. Nút chuyển view ở status bar thêm biểu tượng khay.
- **Rủi ro.** Lớn nhất trong 8 mục: `repo_view.rs` giả định một view một lúc (`view_tabs`, `active_tab`, `parked_tab`); focus và `visible_panes` trong `app.rs` phải tính cả khay. Làm sau cùng trong đợt C, có test hồi quy cho chuyển view hiện tại trước khi sửa.
- File mới: `ui/terminal_dock.rs`. Sửa: `model.rs`, `repo_view.rs`, `app_layout.rs`, `app_shortcuts.rs`, `app.rs`, `ui/chrome.rs`, `ui/code_view.rs`.
- Test: bật/tắt khay giữ nguyên tab hai bên; phím đi đúng bên đang focus; `state.json` cũ đọc được.

### 3. Tự cập nhật (đợt D)

- **Kiểm tra.** Mỗi ngày một lần và khi bấm "Check for updates": `curl` tới GitHub Releases API (`/releases/latest`), so `tag_name` với `CARGO_PKG_VERSION`. Có công tắc tắt trong Settings.
- **Tải và xác minh.** Tải `Repodeck.zip` và `Repodeck.zip.sha256` (script `package-release.sh` đã tính sha256; thêm bước upload file này), so sha256, giải nén bằng `ditto -x -k` vào thư mục tạm, `codesign --verify --strict`.
- **Thay app.** Đổi tên theo đúng cách `build-app.sh` đang làm (staging → swap → xoá bản cũ), rồi `lsregister -f`. Không tự khởi động lại: hiện "Restart to update" / "Later", vì có thể agent đang chạy.
- **Không tự cập nhật khi** app không nằm trong `/Applications` hoặc là bản `cargo run`.
- **UI.** Chip nhỏ ở status bar "Update 0.2.0" khi có bản mới. Settings → Appearance thêm thẻ "Updates": phiên bản hiện tại, công tắc tự kiểm tra, nút kiểm tra, liên kết ghi chú phát hành, thanh tiến độ khi tải.
- File mới: `updater.rs` (kiểm tra, tải, xác minh), `updater_install.rs` (thay bundle), `ui/settings/updates.rs`. Sửa: `script/package-release.sh`, `ui/chrome.rs`, `model.rs`.
- Test: so sánh phiên bản; sha256 sai thì dừng; không chạy ngoài `/Applications`. Thay bundle thử bằng thư mục tạm.

## 3. Việc cần chủ dự án quyết

| # | Câu hỏi | Đề xuất |
|---|---|---|
| 1 | Khay terminal ở đáy hay bên phải? | Đáy mặc định, có cài đặt đổi sang phải |
| 2 | Hàng đợi có gửi tiếp khi agent báo lỗi không? | Không; tạm dừng và hiện "Paused" |
| 3 | Bản phát hành ký bằng gì? | Developer ID. Ký bằng chứng chỉ cục bộ thì mỗi lần cập nhật macOS có thể hỏi lại quyền |
| 4 | Repo phát hành có đúng là `MinhQuang28/simple-terminal` (theo README)? | Xác nhận trước đợt D |
| 5 | Tự cập nhật gọi GitHub mỗi ngày, mặc định bật hay tắt? | Bật, có công tắc tắt |

Câu 1–2 chỉ ảnh hưởng mặc định nên không chặn việc bắt đầu. Câu 3–4 chặn đợt D.

## 4. Định nghĩa "xong" cho mỗi tính năng

1. `cargo build` không cảnh báo, `cargo test` qua.
2. Có test cho logic và ít nhất một test headless cho UI.
3. Đã chụp `repodeck shot` trên bản chạy riêng và so với mô tả UI ở trên.
4. README cập nhật mục tính năng và bảng phím.
5. Lệnh mới có trong palette và trang Keyboard.
