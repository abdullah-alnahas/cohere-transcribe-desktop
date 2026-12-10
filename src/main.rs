#![cfg_attr(windows, windows_subsystem = "windows")]

//! gpui desktop entry point (Spec 12): registers the embedded
//! Inter + Noto Sans Arabic fonts, binds the text-input
//! keymap, and opens the single `TranscribeView` window. Closing the
//! last window quits the app, which fires the view's `on_app_quit`
//! cleanup (cancel job/download, shut the worker down).

mod app;
mod i18n;
mod settings;
mod text_input;

use std::borrow::Cow;

use gpui::{
    prelude::*, px, size, App, Bounds, KeyBinding, TitlebarOptions, WindowBounds,
    WindowDecorations, WindowOptions,
};
use gpui_platform::application;

use app::{TranscribeView, FONT_FILES};

/// Spec 14 master icon (512x512 PNG, assets/icon/icon.png).
static ICON_PNG: &[u8] = include_bytes!("../assets/icon/icon.png");
use text_input::{
    Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right, SelectAll, SelectLeft, SelectRight,
};

fn main() {
    application().run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(FONT_FILES.iter().map(|b| Cow::Borrowed(*b)).collect())
            .expect("embedded fonts must register");

        // Text-editing keymap for the path field (adapted from gpui's
        // input example): plain navigation works everywhere, and both
        // ctrl- and cmd- variants are bound for select-all/copy/paste/
        // cut so Linux and macOS conventions both work (Spec 12).
        cx.bind_keys([
            KeyBinding::new("backspace", Backspace, None),
            KeyBinding::new("delete", Delete, None),
            KeyBinding::new("left", Left, None),
            KeyBinding::new("right", Right, None),
            KeyBinding::new("shift-left", SelectLeft, None),
            KeyBinding::new("shift-right", SelectRight, None),
            KeyBinding::new("home", Home, None),
            KeyBinding::new("end", End, None),
            KeyBinding::new("ctrl-a", SelectAll, None),
            KeyBinding::new("cmd-a", SelectAll, None),
            KeyBinding::new("ctrl-c", Copy, None),
            KeyBinding::new("cmd-c", Copy, None),
            KeyBinding::new("ctrl-v", Paste, None),
            KeyBinding::new("cmd-v", Paste, None),
            KeyBinding::new("ctrl-x", Cut, None),
            KeyBinding::new("cmd-x", Cut, None),
        ]);

        cx.on_window_closed(|cx, _window_id| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        // Startup UI language (Spec 13): env override, else English.
        // The view re-reads the same env var, so title/placeholder here
        // match its initial copy; switching language in the settings
        // popover updates the placeholder via the view.
        let ui_strings = i18n::UiLang::from_env().strings();
        // Spec 14: window icon from the embedded master PNG (gpui wants a
        // decoded RGBA image). Non-fatal: on failure the window keeps the
        // platform default icon.
        let window_icon = image::load_from_memory(ICON_PNG)
            .ok()
            .map(|img| std::sync::Arc::new(img.into_rgba8()));
        let bounds = Bounds::centered(None, size(px(780.), px(700.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(520.), px(420.))),
                titlebar: Some(TitlebarOptions {
                    title: Some(ui_strings.app_title.into()),
                    ..Default::default()
                }),
                // Linux: draw our own titlebar (drag strip + window
                // controls in the view). Wayland compositors offer
                // no server-side frame to rely on, so the egui-era
                // default left the window with no grab bar at all.
                window_decorations: cfg!(target_os = "linux").then_some(WindowDecorations::Client),
                icon: window_icon,
                ..Default::default()
            },
            |window, cx| {
                let path_input = cx.new(|cx| {
                    text_input::PathTextInput::new(
                        i18n::path_placeholder(i18n::UiLang::from_env()),
                        cx,
                    )
                });
                // Focus the path field on open (the input example does
                // the same after `open_window` resolves; here the
                // builder closure already has the window).
                let focus = path_input.read(cx).handle();
                window.focus(&focus, cx);
                cx.new(|cx| TranscribeView::new(path_input, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
