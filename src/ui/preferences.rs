use crate::i18n::{SUPPORTED_LANGUAGES, set_language, t};
use crate::renderer::graphviz;
use crate::settings::AppSettings;
use adw::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

const GRAPHVIZ_SOURCE_CODES: &[&str] = &["auto", "host", "bundled"];

pub fn show<F>(parent: &impl IsA<gtk4::Widget>, settings: Rc<RefCell<AppSettings>>, on_change: F)
where
    F: Fn(&AppSettings, bool) + 'static,
{
    let dialog = adw::PreferencesDialog::builder()
        .title(t("Preferences"))
        .build();

    let page = adw::PreferencesPage::new();

    // 1. Language Group (9 languages + System auto)
    let lang_group = adw::PreferencesGroup::builder()
        .title(t("Language"))
        .build();

    let lang_labels: Vec<String> = SUPPORTED_LANGUAGES
        .iter()
        .map(|l| {
            if l.code == "system" {
                t("System Default")
            } else {
                l.native_name.to_string()
            }
        })
        .collect();
    let lang_refs: Vec<&str> = lang_labels.iter().map(String::as_str).collect();
    let lang_model = gtk4::StringList::new(&lang_refs);
    let current_lang = settings.borrow().language.clone();
    let selected_idx = SUPPORTED_LANGUAGES
        .iter()
        .position(|l| l.code == current_lang)
        .unwrap_or(0) as u32;

    let lang_row = adw::ComboRow::builder()
        .title(t("Interface Language"))
        .subtitle(t("Follows system locale by default or overrides instantly"))
        .model(&lang_model)
        .selected(selected_idx)
        .build();
    lang_group.add(&lang_row);
    page.add(&lang_group);

    // 2. Editor & Preview Group
    let editor_group = adw::PreferencesGroup::builder()
        .title(t("Editor & Preview"))
        .build();

    let gv_labels = [t("Automatic"), t("System (Host)"), t("Bundled / Local")];
    let gv_refs: Vec<&str> = gv_labels.iter().map(String::as_str).collect();
    let gv_model = gtk4::StringList::new(&gv_refs);
    let cur_gv = settings.borrow().graphviz_source.clone();
    let gv_idx = GRAPHVIZ_SOURCE_CODES
        .iter()
        .position(|c| *c == cur_gv)
        .unwrap_or(0) as u32;
    let gv_source_row = adw::ComboRow::builder()
        .title(t("Graphviz Source"))
        .subtitle(t("Choose between system Graphviz or bundled/local binary"))
        .model(&gv_model)
        .selected(gv_idx)
        .build();
    editor_group.add(&gv_source_row);

    let debounce_adj = gtk4::Adjustment::new(
        settings.borrow().debounce_ms as f64,
        50.0,
        1000.0,
        25.0,
        100.0,
        0.0,
    );
    let debounce_row = adw::SpinRow::builder()
        .title(t("Preview Delay (Debounce)"))
        .subtitle(t("Wait time after last keystroke before rendering Graphviz (ms)"))
        .adjustment(&debounce_adj)
        .build();
    editor_group.add(&debounce_row);

    let font_adj = gtk4::Adjustment::new(
        settings.borrow().editor_font_size as f64,
        9.0,
        24.0,
        1.0,
        2.0,
        0.0,
    );
    let font_row = adw::SpinRow::builder()
        .title(t("Editor Font Size"))
        .adjustment(&font_adj)
        .build();
    editor_group.add(&font_row);

    let sym_row = adw::SwitchRow::builder()
        .title(t("Show Ergonomic DOT Symbol Bar"))
        .subtitle(t("Quick buttons for ->, [label=\"…\"], cluster {…}, {rank=same}"))
        .active(settings.borrow().show_symbol_bar)
        .build();
    editor_group.add(&sym_row);

    page.add(&editor_group);
    dialog.add(&page);

    let on_change = Rc::new(on_change);

    {
        let settings = settings.clone();
        let on_change = on_change.clone();
        let dialog_ref = dialog.clone();
        lang_row.connect_selected_notify(move |row| {
            let idx = row.selected() as usize;
            if let Some(opt) = SUPPORTED_LANGUAGES.get(idx) {
                let mut s = settings.borrow_mut();
                if s.language != opt.code {
                    s.language = opt.code.to_string();
                    set_language(&s.language);
                    s.save();
                    on_change(&s, true);
                    dialog_ref.add_toast(adw::Toast::new(&t(
                        "Language changed. Reopen dialogs or continue editing immediately.",
                    )));
                }
            }
        });
    }

    {
        let settings = settings.clone();
        let on_change = on_change.clone();
        gv_source_row.connect_selected_notify(move |row| {
            let idx = row.selected() as usize;
            if let Some(code) = GRAPHVIZ_SOURCE_CODES.get(idx) {
                let mut s = settings.borrow_mut();
                if s.graphviz_source != *code {
                    s.graphviz_source = (*code).to_string();
                    graphviz::set_source_preference(&s.graphviz_source);
                    s.save();
                    on_change(&s, false);
                }
            }
        });
    }

    {
        let settings = settings.clone();
        let on_change = on_change.clone();
        debounce_row.connect_value_notify(move |row| {
            let mut s = settings.borrow_mut();
            s.debounce_ms = row.value().round() as u32;
            s.save();
            on_change(&s, false);
        });
    }

    {
        let settings = settings.clone();
        let on_change = on_change.clone();
        font_row.connect_value_notify(move |row| {
            let mut s = settings.borrow_mut();
            s.editor_font_size = row.value().round() as u32;
            s.save();
            on_change(&s, false);
        });
    }

    {
        let settings = settings.clone();
        let on_change = on_change.clone();
        sym_row.connect_active_notify(move |row| {
            let mut s = settings.borrow_mut();
            s.show_symbol_bar = row.is_active();
            s.save();
            on_change(&s, false);
        });
    }

    dialog.present(Some(parent));
}
