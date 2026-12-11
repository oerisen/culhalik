use crate::i18n::t;
use adw::prelude::*;

#[cfg(feature = "gnome_50")]
pub fn show(parent: &impl IsA<gtk4::Widget>) {
    let dialog = adw::ShortcutsDialog::new();

    let file_sec = adw::ShortcutsSection::new(Some(&t("File Operations")));
    file_sec.add(adw::ShortcutsItem::new(&t("New Document"), "<Control>n"));
    file_sec.add(adw::ShortcutsItem::new(&t("Open DOT File"), "<Control>o"));
    file_sec.add(adw::ShortcutsItem::new(&t("Save DOT File"), "<Control>s"));
    file_sec.add(adw::ShortcutsItem::new(&t("Save As…"), "<Control><Shift>s"));
    dialog.add(file_sec);

    let edit_sec = adw::ShortcutsSection::new(Some(&t("Editing & Tools")));
    edit_sec.add(adw::ShortcutsItem::new(&t("Undo"), "<Control>z"));
    edit_sec.add(adw::ShortcutsItem::new(&t("Redo"), "<Control><Shift>z"));
    edit_sec.add(adw::ShortcutsItem::new(&t("Select / Inspect (V)"), "v"));
    edit_sec.add(adw::ShortcutsItem::new(&t("Add Node (N)"), "n"));
    edit_sec.add(adw::ShortcutsItem::new(&t("Connect Edge (E)"), "e"));
    dialog.add(edit_sec);

    let view_sec = adw::ShortcutsSection::new(Some(&t("Navigation & View")));
    view_sec.add(adw::ShortcutsItem::new(&t("Editor Only"), "<Alt>1"));
    view_sec.add(adw::ShortcutsItem::new(&t("Viewer Only"), "<Alt>2"));
    view_sec.add(adw::ShortcutsItem::new(&t("Split View (Both)"), "<Alt>3"));
    view_sec.add(adw::ShortcutsItem::new(&t("Pan Canvas"), "Up Down Left Right"));
    view_sec.add(adw::ShortcutsItem::new(&t("Fit to View"), "f"));
    view_sec.add(adw::ShortcutsItem::new(&t("Zoom In"), "<Control>plus"));
    view_sec.add(adw::ShortcutsItem::new(&t("Zoom Out"), "<Control>minus"));
    view_sec.add(adw::ShortcutsItem::new(&t("Reset Zoom"), "<Control>0"));
    view_sec.add(adw::ShortcutsItem::new(&t("Toggle Symbol Bar"), "F8"));
    dialog.add(view_sec);

    let gen_sec = adw::ShortcutsSection::new(Some(&t("General")));
    gen_sec.add(adw::ShortcutsItem::new(&t("Preferences"), "<Control>comma"));
    gen_sec.add(adw::ShortcutsItem::new(&t("Help & Environment"), "F1"));
    gen_sec.add(adw::ShortcutsItem::new(
        &t("Keyboard Shortcuts"),
        "<Control>question",
    ));
    gen_sec.add(adw::ShortcutsItem::new(&t("Quit"), "<Control>q"));
    dialog.add(gen_sec);

    dialog.present(Some(parent));
}

#[cfg(not(feature = "gnome_50"))]
pub fn show(parent: &impl IsA<gtk4::Widget>) {
    let dialog = adw::Dialog::builder()
        .title(t("Keyboard Shortcuts"))
        .content_width(520)
        .content_height(500)
        .build();

    let toolbar_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let page = adw::PreferencesPage::new();

    let file_group = adw::PreferencesGroup::builder()
        .title(t("File Operations"))
        .build();
    file_group.add(&shortcut_row(&t("New Document"), "<Control>n"));
    file_group.add(&shortcut_row(&t("Open DOT File"), "<Control>o"));
    file_group.add(&shortcut_row(&t("Save DOT File"), "<Control>s"));
    file_group.add(&shortcut_row(&t("Save As…"), "<Control><Shift>s"));
    page.add(&file_group);

    let edit_group = adw::PreferencesGroup::builder()
        .title(t("Editing & Tools"))
        .build();
    edit_group.add(&shortcut_row(&t("Undo"), "<Control>z"));
    edit_group.add(&shortcut_row(&t("Redo"), "<Control><Shift>z"));
    edit_group.add(&shortcut_row(&t("Select / Inspect (V)"), "v"));
    edit_group.add(&shortcut_row(&t("Add Node (N)"), "n"));
    edit_group.add(&shortcut_row(&t("Connect Edge (E)"), "e"));
    page.add(&edit_group);

    let view_group = adw::PreferencesGroup::builder()
        .title(t("Navigation & View"))
        .build();
    view_group.add(&shortcut_row(&t("Editor Only"), "<Alt>1"));
    view_group.add(&shortcut_row(&t("Viewer Only"), "<Alt>2"));
    view_group.add(&shortcut_row(&t("Split View (Both)"), "<Alt>3"));
    view_group.add(&shortcut_row(&t("Pan Canvas"), "Up Down Left Right"));
    view_group.add(&shortcut_row(&t("Fit to View"), "f"));
    view_group.add(&shortcut_row(&t("Zoom In"), "<Control>plus"));
    view_group.add(&shortcut_row(&t("Zoom Out"), "<Control>minus"));
    view_group.add(&shortcut_row(&t("Reset Zoom"), "<Control>0"));
    view_group.add(&shortcut_row(&t("Toggle Symbol Bar"), "F8"));
    page.add(&view_group);

    let gen_group = adw::PreferencesGroup::builder()
        .title(t("General"))
        .build();
    gen_group.add(&shortcut_row(&t("Preferences"), "<Control>comma"));
    gen_group.add(&shortcut_row(&t("Help & Environment"), "F1"));
    gen_group.add(&shortcut_row(&t("Keyboard Shortcuts"), "<Control>question"));
    gen_group.add(&shortcut_row(&t("Quit"), "<Control>q"));
    page.add(&gen_group);

    let scrolled = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build();
    toolbar_view.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar_view));

    dialog.present(Some(parent));
}

#[cfg(not(feature = "gnome_50"))]
fn shortcut_row(title: &str, accel: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    let keycap = gtk4::ShortcutLabel::new(accel);
    keycap.set_valign(gtk4::Align::Center);
    row.add_suffix(&keycap);
    row
}
