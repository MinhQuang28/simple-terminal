use eframe::egui::Color32;

use super::*;

#[test]
fn tells_images_by_extension() {
    assert!(is_image(Path::new("/a/Screenshot 1.PNG")));
    assert!(is_image(Path::new("/a/photo.heic")));
    assert!(!is_image(Path::new("/a/notes.md")));
    assert!(!is_image(Path::new("/a/png")));
}

/// By path alone: macOS lets nothing be listed or removed in a real folder of this name.
#[test]
fn knows_a_screenshot_macos_is_about_to_remove() {
    let dropped = "/var/folders/x/T/TemporaryItems/NSIRD_screencaptureui_a1/Screenshot 1.png";
    assert!(is_temporary_screenshot(Path::new(dropped)));
    let file = Path::new("/Users/me/NSIRD_notes/a.png");
    assert!(!is_temporary_screenshot(file));
    assert_eq!(keep(file), file);
}

#[test]
fn a_kept_copy_outlives_the_file() {
    let file = std::env::temp_dir().join(format!("repodeck-drop-{}.jpg", uuid::Uuid::new_v4()));
    fs::write(&file, b"image").unwrap();
    let kept = clipboard_image::keep_copy(&file).unwrap();
    fs::remove_file(&file).unwrap();
    assert_eq!(fs::read(&kept).unwrap(), b"image");
    assert!(is_image(&kept));
    fs::remove_file(kept).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn loads_a_thumbnail_of_an_image_file() {
    let image = ColorImage::filled([800, 400], Color32::from_rgb(200, 30, 30));
    let path = clipboard_image::save_png(&image).unwrap();
    let thumb = load(&path, 200);
    assert_eq!(dimensions(&path), Some((800, 400)));
    fs::remove_file(path).unwrap();
    assert_eq!(thumb.unwrap().size, [200, 100]);
    assert!(load(Path::new("/nonexistent.png"), 200).is_none());
}
