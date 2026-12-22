use std::fs;

use eframe::egui::{Color32, ColorImage};

use super::*;
use crate::clipboard_image;

fn folder(files: &[&str]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("repodeck-reply-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(dir.join("shots")).unwrap();
    files.iter().for_each(|file| fs::write(dir.join(file), b"x").unwrap());
    dir
}

#[test]
fn finds_images_however_the_reply_writes_them() {
    let dir = folder(&["a.png", "shots/b.JPG", "shots/My Shot 2.webp", "notes.md"]);
    let abs = dir.display();
    let names = |text: &str| -> Vec<String> {
        let found = image_paths(text, &dir);
        found.iter().map(|p| p.strip_prefix(&dir).unwrap().display().to_string()).collect()
    };
    assert_eq!(names(&format!("Đã lưu ở {abs}/a.png.")), ["a.png"]);
    assert_eq!(names("- `shots/b.JPG`: before\n- **a.png**, after"), ["shots/b.JPG", "a.png"]);
    assert_eq!(names(&format!("![x]({abs}/a.png) and [y](./shots/b.JPG)")), ["a.png", "shots/b.JPG"]);
    assert_eq!(names(&format!("See {abs}/shots/My Shot 2.webp for it")), ["shots/My Shot 2.webp"]);
    assert_eq!(names("| `shots/My Shot 2.webp` | a.png | a.png |"), ["shots/My Shot 2.webp", "a.png"]);
    if cfg!(target_os = "macos") {
        assert_eq!(names(&format!("[s]({abs}/shots/My%20Shot%202.webp)")), ["shots/My Shot 2.webp"]);
        assert_eq!(names(&format!("file://{abs}/a.png")), ["a.png"]);
    }
    assert!(names("missing.png, https://x.io/a.png, notes.md, a.pngx, .png and shots").is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn a_reply_shows_once_read_and_goes_when_dismissed() {
    let ctx = Context::default();
    let png = clipboard_image::save_png(&ColorImage::filled([40, 20], Color32::RED)).unwrap();
    let broken = folder(&["broken.png"]);
    let text = format!("Saved {} and {}/broken.png", png.display(), broken.display());
    let mut images = ReplyImages::default();
    images.replied(Reply { text, cwd: None });
    let deadline = Instant::now() + Duration::from_secs(15);
    while !images.update(Path::new("/"), &ctx) {
        assert!(Instant::now() < deadline, "never shown");
        std::thread::sleep(Duration::from_millis(20));
    }
    let shown: Vec<_> = images.images.iter().map(|i| i.path.clone()).collect();
    assert_eq!(shown, std::slice::from_ref(&png), "one that can't be drawn is left out");

    images.dismiss();
    assert!(images.update(Path::new("/"), &ctx), "fades out first");
    images.leaving = Instant::now().checked_sub(FADE_OUT);
    assert!(!images.update(Path::new("/"), &ctx));

    images.replied(Reply { text: "Saved nothing.".into(), cwd: None });
    assert!(!images.update(Path::new("/"), &ctx));
    fs::remove_file(png).unwrap();
    fs::remove_dir_all(broken).unwrap();
}
