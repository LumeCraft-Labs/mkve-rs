#![windows_subsystem = "windows"]

mod app;
mod i18n;
mod mkvtoolnix;
mod model;
mod state;

use cpui::{Bitmap, Options};

fn main() -> Result<(), cpui::Error> {
    let i18n = i18n::init_i18n();
    let icon = Bitmap::from_png(include_bytes!("components/icon.png"))
        .expect("embedded application icon must be a valid PNG");
    let options = Options::new("mkve-rs")
        .size(720, 560)
        .min_size(560, 480)
        .centered()
        .app_id("io.github.LumeCraft-Labs.mkve-rs")
        .icon(icon)
        .locale(i18n.cpui_locale());

    cpui::run(options, app::MkveApp::new(i18n))
}
