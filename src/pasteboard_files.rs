//! Files on a macOS pasteboard: copied in Finder, or handed to the app's Services.

use std::path::PathBuf;

/// The files on the clipboard, if it holds any. Their text there is only the bare name, which a
/// program can't open.
pub fn copied() -> Vec<PathBuf> {
    platform::copied()
}

/// The path a `file://` URL names.
pub fn url_path(url: &str) -> Option<PathBuf> {
    url.starts_with("file://").then(|| platform::url_path(url)).flatten()
}

#[cfg(target_os = "macos")]
pub use platform::file_paths;

#[cfg(target_os = "macos")]
mod platform {
    use std::path::PathBuf;

    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL};
    use objc2_foundation::{NSString, NSURL};

    pub fn copied() -> Vec<PathBuf> {
        file_paths(&NSPasteboard::generalPasteboard())
    }

    pub fn file_paths(pboard: &NSPasteboard) -> Vec<PathBuf> {
        let Some(items) = pboard.pasteboardItems() else { return Vec::new() };
        items
            .iter()
            .filter_map(|item| {
                // SAFETY: AppKit's pasteboard type constants are immutable statics.
                let url = item.stringForType(unsafe { NSPasteboardTypeFileURL })?;
                path_of(&url)
            })
            .collect()
    }

    pub fn url_path(url: &str) -> Option<PathBuf> {
        path_of(&NSString::from_str(url))
    }

    fn path_of(url: &NSString) -> Option<PathBuf> {
        let path = NSURL::URLWithString(url)?.path()?;
        Some(PathBuf::from(path.to_string()))
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    pub fn copied() -> Vec<std::path::PathBuf> {
        Vec::new()
    }

    pub fn url_path(url: &str) -> Option<std::path::PathBuf> {
        url.strip_prefix("file://").map(Into::into)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypeString};
    use objc2_foundation::NSString;

    use super::*;

    #[test]
    fn reads_the_whole_path_of_a_copied_file() {
        // A pasteboard of its own, so the user's clipboard is left alone.
        let pboard = NSPasteboard::pasteboardWithUniqueName();
        pboard.clearContents();
        assert!(file_paths(&pboard).is_empty());
        // SAFETY: AppKit's pasteboard type constants are immutable statics.
        let (url, text) = unsafe { (NSPasteboardTypeFileURL, NSPasteboardTypeString) };
        pboard.setString_forType(&NSString::from_str("a b.png"), text);
        assert!(file_paths(&pboard).is_empty(), "text alone is no file");
        pboard.setString_forType(&NSString::from_str("file:///tmp/a%20b.png"), url);
        assert_eq!(file_paths(&pboard), [PathBuf::from("/tmp/a b.png")]);
    }
}
