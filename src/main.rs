#![windows_subsystem = "windows"]

mod app;
mod components;
mod i18n;
mod mkvtoolnix;
mod model;
mod state;

use gpui::{App, AppContext, Application, WindowOptions, px, size};

use yororen_ui::assets::UiAsset;
use yororen_ui::component;
use yororen_ui::theme::GlobalTheme;

fn main() {
    let application = Application::new().with_assets(UiAsset);

    application.run(|cx: &mut App| {
        component::init(cx);
        cx.set_global(GlobalTheme::new(cx.window_appearance()));
        cx.set_global(i18n::init_i18n());
        cx.set_global(state::AppState::default());

        let options = WindowOptions {
            titlebar: Some(gpui::TitlebarOptions {
                title: Some("mkve-rs".into()),
                ..Default::default()
            }),
            window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
                None,
                size(px(720.0), px(540.0)),
                cx,
            ))),
            window_min_size: Some(size(px(540.0), px(480.0))),
            ..Default::default()
        };

        cx.open_window(options, |_, cx| cx.new(|cx| app::MkveApp::new(cx)))
            .unwrap();
    });
}
