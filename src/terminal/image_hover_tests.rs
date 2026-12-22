use super::*;

#[test]
fn the_card_goes_under_the_link_or_above_it_near_the_bottom() {
    let pane = Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0));
    let size = vec2(376.0, 286.0);
    let below = place(pane, 140.0, (100.0, 117.0), size);
    assert_eq!((below.left(), below.top()), (140.0, 117.0 + space::XS));
    let above = place(pane, 880.0, (600.0, 617.0), size);
    assert_eq!(above.bottom(), 600.0 - space::XS);
    assert_eq!(above.right(), pane.right() - space::S);
}

#[test]
fn only_links_to_image_files_that_exist_are_shown() {
    let file = std::env::temp_dir().join(format!("repodeck hover {}.png", uuid::Uuid::new_v4()));
    let link = |path: &Path| Link::File { path: path.to_path_buf(), line: None, col: None };
    assert_eq!(image_path(&link(&file)), None, "not there yet");
    std::fs::write(&file, b"x").unwrap();
    assert_eq!(image_path(&link(&file)), Some(file.clone()));
    let url = format!("file://{}", file.display()).replace(' ', "%20");
    if cfg!(target_os = "macos") {
        assert_eq!(image_path(&Link::Url(url)), Some(file.clone()));
    }
    std::fs::remove_file(&file).unwrap();
    assert_eq!(image_path(&Link::Url("https://a.b/c.png".into())), None);
    assert_eq!(image_path(&link(Path::new("/etc/hosts"))), None);
}
