use std::sync::mpsc;

use eframe::egui::{Context, TextureOptions};

use super::*;

#[test]
fn a_thumbnail_fits_keeps_its_shape_and_averages() {
    let mut image = ColorImage::filled([3200, 960], Color32::BLACK);
    for (i, pixel) in image.pixels.iter_mut().enumerate() {
        if i % 2 == 0 {
            *pixel = Color32::WHITE;
        }
    }
    let thumb = thumbnail(&image, 2.0);
    assert_eq!(thumb.size, [320, 96]);
    assert!(thumb.pixels.iter().all(|p| (120..=135).contains(&p.r()) && p.a() == 255));
}

#[test]
fn a_small_or_sliver_image_is_not_scaled_up_or_lost() {
    let image = ColorImage::filled([20, 10], Color32::RED);
    assert_eq!(thumbnail(&image, 2.0), image);
    assert_eq!(thumbnail(&ColorImage::filled([4000, 2], Color32::RED), 2.0).size, [320, 1]);
}

#[test]
fn the_card_sits_above_the_prompt_or_below_it_near_the_top() {
    let pane = Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0));
    let size = vec2(176.0, 112.0);
    let above = place(pane, (580.0, 620.0), size);
    assert_eq!(above.bottom(), 580.0 - space::S);
    assert_eq!(above.right(), pane.right() - space::L);
    let below = place(pane, (60.0, 77.0), size);
    assert_eq!(below.top(), 77.0 + space::S);
    assert!(pane.contains_rect(below));
}

#[test]
fn a_preview_lasts_until_dismissed_and_then_fades() {
    let ctx = Context::default();
    let (tx, rx) = mpsc::channel();
    let mut preview = ImagePreview::new(Uuid::new_v4(), rx);
    assert!(preview.update(), "still being scaled down");
    let image = ColorImage::filled([2, 2], Color32::RED);
    tx.send(ctx.load_texture("thumb", image, TextureOptions::LINEAR)).unwrap();
    drop(tx);
    assert!(preview.update() && preview.shown.is_some());
    preview.dismiss();
    assert!(preview.update(), "fades out first");
    preview.leaving = Instant::now().checked_sub(FADE_OUT);
    assert!(!preview.update());
}
