//! beta desktop: the same sessions as the terminal, in a window.

mod cards;
mod chat;
mod editing;
mod editor;
mod flow;
mod gate;
mod input;
mod keys;
mod palette;
mod panel;
mod root;
mod sheet;
mod sidebar;
mod theme;
mod usage;
mod view;
mod widgets;

use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

fn workspace() -> String {
    let given = std::env::args().nth(1);
    let here = std::env::current_dir().map(|path| path.to_string_lossy().into_owned());
    let chosen = given.or(here.ok()).unwrap_or_else(|| ".".to_string());
    std::fs::canonicalize(&chosen)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or(chosen)
}

fn main() {
    let folder = workspace();
    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                let root = root::Root::new(folder, cx);
                window.focus(&root.focus, cx);
                root
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
