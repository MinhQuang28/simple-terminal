---
name: egui-shortcut-matching
description: egui 0.37 consume_shortcut ignores extra Shift/Alt, and extra Ctrl when the pattern uses Modifiers::COMMAND; check order matters in keymap reviews
metadata:
  type: reference
---

egui 0.37 `consume_shortcut` uses `Modifiers::matches_logically` (egui-0.37.0/src/data/input/modifiers.rs:211,300):
- extra Shift and Alt held by the user are ignored;
- a pattern with `Modifiers::COMMAND` (command=true, mac_cmd=false) also ignores an extra Ctrl, so `cmd+t` fires on ctrl+cmd+t.

**How to apply:** in repodeck keymap reviews (src/keymap.rs DEFAULTS order), the "more modifiers first" order only holds for defaults; user overrides in keys.json can break it.
