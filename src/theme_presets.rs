use crate::theme::{Hex, Theme};

fn theme(name: &str, bg: u32, fg: u32, cursor: u32, selection: u32, ansi: [u32; 16]) -> Theme {
    Theme {
        name: name.into(),
        background: Hex::rgb(bg),
        foreground: Hex::rgb(fg),
        cursor: Hex::rgb(cursor),
        selection: Hex::rgb(selection),
        ansi: ansi.map(Hex::rgb),
    }
}

/// Built-in themes; the first one is the default.
#[rustfmt::skip]
pub fn presets() -> Vec<Theme> {
    vec![
        // Repodeck's own themes share Warp Dark's mix: its hues, each as strong against the background
        // as it is there, on backgrounds of another depth or warmth. Hints stay readable on all of them.
        theme("Repodeck Dark", 0x1b1c1f, 0xc6cad3, 0x718be1, 0x2d3342, [
            0x2a2b30, 0xe25f68, 0x72ca82, 0xdfb45a, 0x718be1, 0xb88fe4, 0x61c4ce, 0xc6cad3,
            0x81848d, 0xf17d84, 0x8ad998, 0xe6c671, 0x8ca0e8, 0xc8a5e9, 0x80d4dd, 0xeceef3,
        ]),
        // Warp's palette with Slate Soft's text: soft grey, and a bright white that isn't pure.
        theme("Warp Dark", 0x27282b, 0xb9bec9, 0x7c97ee, 0x3b3f4b, [
            0x27282b, 0xef6b73, 0x7fd88f, 0xedc268, 0x7c97ee, 0xc59bf2, 0x6fd1dc, 0xb9bec9,
            0x6d6d71, 0xff8a90, 0x98e8a6, 0xf5d47f, 0x98adf5, 0xd6b3f7, 0x8ee3ec, 0xe4e7ed,
        ]),
        // Warp Dark on a near-black background, for a dark room or an OLED display.
        theme("Warp Black", 0x111214, 0xbcc1cb, 0x6a84d9, 0x232836, [
            0x232428, 0xda5861, 0x69c27a, 0xd6ab51, 0x6a84d9, 0xb087dc, 0x58bbc5, 0xbcc1cb,
            0x7a7e87, 0xe8767c, 0x80d08f, 0xddbd68, 0x8499df, 0xc09de0, 0x77cbd4, 0xe4e7ed,
        ]),
        // Soft grey text on blue-grey slate: nothing in it is pure white, bright white included.
        theme("Slate Soft", 0x21252e, 0xb9bec9, 0x7994ea, 0x373d4c, [
            0x1b1e25, 0xeb6870, 0x7cd48c, 0xe9be64, 0x7994ea, 0xc197ee, 0x6bcdd8, 0xb9bec9,
            0x888c97, 0xfb878d, 0x94e4a2, 0xf1d07b, 0x95aaf1, 0xd2aff3, 0x8adee7, 0xe4e7ed,
        ]),
        // Slate Soft lifted a few steps: a lighter background and clearer text, hints included.
        theme("Slate Bright", 0x303742, 0xdde1e9, 0x8da9ff, 0x494f60, [
            0x232831, 0xff7f85, 0x94eda3, 0xffd788, 0x8da9ff, 0xd6b0ff, 0x84e5f1, 0xdde1e9,
            0x9da0a8, 0xfea9ab, 0xaeffbb, 0xffecbc, 0xaec1ff, 0xe5cbff, 0xb2f7fe, 0xeaedf3,
        ]),
        // For long hours of reading: warm grey on a warm dark background, with the hues muted. Text
        // stays between readable and glaring, see the test below.
        theme("Calm Dark", 0x252220, 0xcac5bc, 0x7c93d7, 0x343a49, [
            0x35322f, 0xd97075, 0x89cd94, 0xdebd78, 0x7c93d7, 0xba99de, 0x7dc8d0, 0xcac5bc,
            0x8f8a81, 0xea8d90, 0x9fdda9, 0xe7ce8c, 0x96a7e1, 0xcbb0e5, 0x98d9e0, 0xd8d4cc,
        ]),
        // Three published palettes made for long reading: muted hues on a soft dark background.
        // Sources: sainnhe/everforest (hard), sainnhe/gruvbox-material (medium), rebelot/kanagawa.nvim.
        theme("Everforest Dark", 0x272e33, 0xd3c6aa, 0xd3c6aa, 0x464e53, [
            0x343f44, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
            0x868d80, 0xe67e80, 0xa7c080, 0xdbbc7f, 0x7fbbb3, 0xd699b6, 0x83c092, 0xd3c6aa,
        ]),
        theme("Gruvbox Material", 0x282828, 0xd4be98, 0xa89984, 0x504945, [
            0x665c54, 0xea6962, 0xa9b665, 0xd8a657, 0x7daea3, 0xd3869b, 0x89b482, 0xd4be98,
            0x928374, 0xea6962, 0xa9b665, 0xd8a657, 0x7daea3, 0xd3869b, 0x89b482, 0xd4be98,
        ]),
        theme("Kanagawa Dragon", 0x181616, 0xc5c9c5, 0xc8c093, 0x2d4f67, [
            0x0d0c0c, 0xc4746e, 0x8a9a7b, 0xc4b28a, 0x8ba4b0, 0xa292a3, 0x8ea4a2, 0xc8c093,
            0xa6a69c, 0xe46876, 0x87a987, 0xe6c384, 0x7fb4ca, 0x938aa9, 0x7aa89f, 0xc5c9c5,
        ]),
        // VS Code's Dark+: its editor colours with the terminal palette VS Code ships by default.
        theme("VS Code Dark+", 0x1e1e1e, 0xd4d4d4, 0xaeafad, 0x264f78, [
            0x000000, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5,
            0x666666, 0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xe5e5e5,
        ]),
        theme("One Dark", 0x282c34, 0xabb2bf, 0x528bff, 0x3e4451, [
            0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
            0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xffffff,
        ]),
        theme("Dracula", 0x282a36, 0xf8f8f2, 0xf8f8f2, 0x44475a, [
            0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
            0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
        ]),
        theme("Catppuccin Mocha", 0x1e1e2e, 0xcdd6f4, 0xf5e0dc, 0x45475a, [
            0x45475a, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xbac2de,
            0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xf5c2e7, 0x94e2d5, 0xa6adc8,
        ]),
        theme("Tokyo Night", 0x1a1b26, 0xc0caf5, 0xc0caf5, 0x283457, [
            0x15161e, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xa9b1d6,
            0x414868, 0xf7768e, 0x9ece6a, 0xe0af68, 0x7aa2f7, 0xbb9af7, 0x7dcfff, 0xc0caf5,
        ]),
        theme("Nord", 0x2e3440, 0xd8dee9, 0xd8dee9, 0x434c5e, [
            0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
            0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
        ]),
        theme("Gruvbox Dark", 0x282828, 0xebdbb2, 0xebdbb2, 0x504945, [
            0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
            0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
        ]),
        theme("Solarized Dark", 0x002b36, 0x839496, 0x93a1a1, 0x073642, [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
        ]),
        // Light without the glare of white paper: a warm and a cool background, and the same hues dark
        // enough to read on them, whites included.
        theme("Paper Light", 0xf6f1e7, 0x3b3a36, 0x4960b3, 0xcbd4ec, [
            0x3b3a36, 0xb73444, 0x1a7334, 0x815f03, 0x4960b3, 0x7c52a4, 0x007079, 0x64625e,
            0x6e6d69, 0x9b2d3b, 0x12632c, 0x6a5303, 0x40509a, 0x6b448c, 0x015f66, 0x4a4842,
        ]),
        theme("Mist Light", 0xeef1f5, 0x303846, 0x495fb3, 0xcad3eb, [
            0x303846, 0xb73443, 0x1a7334, 0x805f02, 0x495fb3, 0x7b52a4, 0x007079, 0x5a6372,
            0x646e7d, 0x9a2c3a, 0x12622b, 0x6a5201, 0x3f4f98, 0x6b438c, 0x015f66, 0x434c5a,
        ]),
        theme("Solarized Light", 0xfdf6e3, 0x657b83, 0x586e75, 0xeee8d5, [
            0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
            0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
        ]),
        theme("GitHub Light", 0xffffff, 0x24292f, 0x0969da, 0xc8e1ff, [
            0x24292f, 0xcf222e, 0x116329, 0x4d2d00, 0x0969da, 0x8250df, 0x1b7c83, 0x6e7781,
            0x57606a, 0xa40e26, 0x1a7f37, 0x633c01, 0x218bff, 0xa475f9, 0x3192aa, 0x8c959f,
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contrast::{TEXT_MIN, ratio};

    #[test]
    fn repodecks_own_themes_are_readable_down_to_their_hints() {
        for name in
            ["Repodeck Dark", "Warp Black", "Slate Soft", "Slate Bright", "Calm Dark", "Paper Light", "Mist Light"]
        {
            let theme = presets().into_iter().find(|t| t.name == name).unwrap();
            let bg = theme.background.color();
            assert!(ratio(theme.foreground.color(), theme.selection.color()) >= TEXT_MIN, "{name} selection");
            for (i, color) in theme.ansi.iter().enumerate().skip(1) {
                let ratio = ratio(color.color(), bg);
                assert!(ratio >= TEXT_MIN, "{name} ansi {i}: {ratio}");
            }
        }
    }

    #[test]
    fn long_reading_themes_are_neither_faint_nor_glaring() {
        for name in [
            "Calm Dark",
            "Everforest Dark",
            "Gruvbox Material",
            "Kanagawa Dragon",
            "Slate Bright",
            "Paper Light",
            "Mist Light",
        ] {
            let theme = presets().into_iter().find(|t| t.name == name).unwrap();
            let (bg, fg) = (theme.background.color(), theme.foreground.color());
            assert!((7.0..=11.0).contains(&ratio(fg, bg)), "{name} body text: {}", ratio(fg, bg));
            assert!(ratio(fg, theme.selection.color()) >= TEXT_MIN, "{name} selection");
            // Black is a background colour, and bright black is for hints; the rest is read.
            for (i, color) in theme.ansi.iter().enumerate().skip(1) {
                let (ratio, min) = (ratio(color.color(), bg), if i == 8 { 4.0 } else { TEXT_MIN });
                assert!((min..=11.0).contains(&ratio), "{name} ansi {i}: {ratio}");
            }
        }
    }
}
