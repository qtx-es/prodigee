pub mod app;
mod audio;
pub mod desk;
mod dress;
pub mod export;
mod grid;
mod hand;
mod hue;
mod keys;
mod look;
pub mod mcp;
mod midi;
mod outside;
mod picture;
mod piano;
mod rack;
mod room;
mod screen;
mod studio;
mod safe;
pub mod sequencer;
mod tune;
mod widgets;

/// That of the window, the same as in the site: it comes from `www/favicon.svg`.
pub fn icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("icon.png")).expect("tested")
}

#[test]
fn the_icon_is_read() {
    let icon = icon();
    assert_eq!((icon.width, icon.height, icon.rgba.len()), (256, 256, 256 * 256 * 4));
}
