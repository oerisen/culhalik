mod config;
mod diagnostics;
mod dot;
mod i18n;
mod renderer;
mod settings;
mod ui;

use crate::settings::AppSettings;
use crate::ui::window::CulhalikWindow;
use adw::prelude::*;
use gtk4::{gdk, gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

const APP_CSS: &str = include_str!("../data/style.css");

fn main() -> glib::ExitCode {
    let loaded_settings = AppSettings::load();
    i18n::init(&loaded_settings.language);
    renderer::graphviz::set_source_preference(&loaded_settings.graphviz_source);
    let settings = Rc::new(RefCell::new(loaded_settings));

    let app = adw::Application::builder()
        .application_id(config::APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    app.connect_startup(|app| {
        gtk4::Window::set_default_icon_name(config::APP_ID);
        load_css();
        install_accelerators(app);
    });

    {
        let settings = settings.clone();
        app.connect_activate(move |app| {
            let win = CulhalikWindow::new(app, settings.clone());
            win.present();
        });
    }

    {
        let settings = settings.clone();
        app.connect_open(move |app, files, _hint| {
            let win = CulhalikWindow::new(app, settings.clone());
            if let Some(first) = files.first()
                && let Some(path) = first.path()
            {
                win.open_path(path);
            }
            win.present();
        });
    }

    app.run()
}

fn load_css() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(APP_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn install_accelerators(app: &adw::Application) {
    let quit_action = gio::SimpleAction::new("quit", None);
    {
        let app_weak = app.downgrade();
        quit_action.connect_activate(move |_, _| {
            if let Some(a) = app_weak.upgrade() {
                a.quit();
            }
        });
    }
    app.add_action(&quit_action);

    let accels: &[(&str, &[&str])] = &[
        ("app.quit", &["<Control>q"]),
        ("win.new", &["<Control>n"]),
        ("win.open", &["<Control>o"]),
        ("win.save", &["<Control>s"]),
        ("win.save-as", &["<Control><Shift>s"]),
        ("win.undo", &["<Control>z"]),
        ("win.redo", &["<Control><Shift>z", "<Control>y"]),
        ("win.toggle-symbol-bar", &["F8"]),
        ("win.preferences", &["<Control>comma"]),
        ("win.help", &["F1"]),
        ("win.shortcuts", &["<Control>question"]),
        ("win.zoom-in", &["<Control>plus", "<Control>equal"]),
        ("win.zoom-out", &["<Control>minus"]),
        ("win.zoom-reset", &["<Control>0"]),
        ("win.view-editor", &["<Alt>1"]),
        ("win.view-preview", &["<Alt>2"]),
        ("win.view-both", &["<Alt>3"]),
    ];

    for (action, keys) in accels {
        app.set_accels_for_action(action, keys);
    }
}
