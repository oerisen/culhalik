use crate::diagnostics::RuntimeDiagnostics;
use crate::i18n::t;
use adw::prelude::*;

pub fn show(parent: &impl IsA<gtk4::Widget>) {
    let diag = RuntimeDiagnostics::collect();

    let dialog = adw::Dialog::builder()
        .title(t("Help & Environment"))
        .content_width(600)
        .content_height(560)
        .build();

    let toolbar_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let page = adw::PreferencesPage::new();

    // 1. Support Education (Voluntary Donations) — shown at the top
    let support_group = build_support_education_group(parent);
    page.add(&support_group);

    // 2. What is Culhalik & Graphviz DOT?
    let intro_group = adw::PreferencesGroup::builder()
        .title(t("What is Culhalik & Graphviz DOT?"))
        .build();
    let intro_label = gtk4::Label::builder()
        .label(t("Graphviz is an open-source graph visualization engine that lays out diagrams automatically from declarative DOT code. Culhalik combines a GNOME HIG code editor with live SVG preview and bidirectional visual drawing tools so you can write code or edit visually without losing formatting."))
        .wrap(true)
        .xalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .selectable(true)
        .build();
    let intro_box = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    intro_box.append(&intro_label);
    intro_group.add(&intro_box);
    page.add(&intro_group);

    // 2. Live Runtime Environment Diagnostics (Graphviz version, Flatpak vs Native, Engines, GTK/Adw)
    let env_group = adw::PreferencesGroup::builder()
        .title(t("Runtime Environment"))
        .build();

    let packaging_val = if diag.is_flatpak {
        match &diag.flatpak_runtime {
            Some(rt) => format!("{} ({rt})", t("Flatpak Sandbox")),
            None => t("Flatpak Sandbox"),
        }
    } else {
        t("Native Host Installation")
    };
    env_group.add(&info_row(&t("Packaging & Sandbox"), &packaging_val));
    env_group.add(&info_row(&t("Architecture"), &diag.arch));

    let gv_ver = diag
        .graphviz_version
        .clone()
        .unwrap_or_else(|| t("Not Installed"));
    env_group.add(&info_row(&t("Graphviz Version"), &gv_ver));

    let gv_path = diag
        .graphviz_binary_path
        .clone()
        .unwrap_or_else(|| "—".to_string());
    env_group.add(&info_row(&t("Graphviz Binary Path"), &gv_path));

    let engines_str = if diag.available_engines.is_empty() {
        "—".to_string()
    } else {
        diag.available_engines.join(", ")
    };
    env_group.add(&info_row(&t("Available Layout Engines"), &engines_str));

    let triangulation_val = match diag.triangulation_support {
        Some(true) => t("Enabled (sfdp / overlap=prism)"),
        Some(false) => t("Not available"),
        None => "—".to_string(),
    };
    env_group.add(&info_row(&t("Triangulation (GTS)"), &triangulation_val));

    let plugins_str = if diag.graphviz_plugins.is_empty() {
        "—".to_string()
    } else {
        diag.graphviz_plugins.join(", ")
    };
    env_group.add(&info_row(&t("Active Graphviz Plugins"), &plugins_str));

    let gtk_adw = format!("GTK {} • libadwaita {}", diag.gtk_version, diag.adw_version);
    env_group.add(&info_row(&t("GTK / libadwaita"), &gtk_adw));
    env_group.add(&info_row(&t("GNOME Target"), &diag.gnome_target_profile));

    page.add(&env_group);

    // 3. Layout Engines Guide
    let engines_group = adw::PreferencesGroup::builder()
        .title(t("Layout Engines Guide"))
        .build();
    let engines_label = gtk4::Label::builder()
        .label(t("dot: Hierarchical / directed flowcharts (default)\nneato: Spring-model undirected networks (modes: major, KK, hier, ipsep)\nfdp / sfdp: Force-directed large graphs (GTS triangulation / overlap=prism)\ncirco: Circular layouts\ntwopi: Radial tree layouts\nosage: Clustered / nested subgraph layouts\npatchwork: Squarified treemap layouts"))
        .wrap(true)
        .xalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .selectable(true)
        .build();
    let engines_box = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    engines_box.append(&engines_label);
    engines_group.add(&engines_box);
    page.add(&engines_group);

    // 4. Quick Drawing Guide
    let guide_group = adw::PreferencesGroup::builder()
        .title(t("Quick Drawing Guide"))
        .build();
    let guide_label = gtk4::Label::builder()
        .label(t("• Click any node or edge in the preview to edit label, shape, and Adwaita fill colors.\n• Use the inner-left vertical OSD tool rail to add nodes, connect edges, or change global diagram font and background.\n• Click the + port on a selected node to connect directly without changing modes.\n• Use the bottom symbol bar to insert ->, [label=\"…\"], and cluster {…} effortlessly on any keyboard layout."))
        .wrap(true)
        .xalign(0.0)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(14)
        .margin_end(14)
        .selectable(true)
        .build();
    let guide_box = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    guide_box.append(&guide_label);
    guide_group.add(&guide_box);
    page.add(&guide_group);

    let scrolled = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build();
    toolbar_view.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar_view));

    dialog.present(Some(parent));
}

fn info_row(title: &str, value: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .subtitle(value)
        .css_classes(["property"])
        .build()
}


pub fn show_donate(parent: &impl IsA<gtk4::Widget>) {
    let dialog = adw::Dialog::builder()
        .title(t("Support Education (Donations)"))
        .content_width(520)
        .content_height(360)
        .build();

    let toolbar_view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    toolbar_view.add_top_bar(&header);

    let page = adw::PreferencesPage::new();
    page.add(&build_support_education_group(parent));

    let scrolled = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .child(&page)
        .build();
    toolbar_view.set_content(Some(&scrolled));
    dialog.set_child(Some(&toolbar_view));
    dialog.present(Some(parent));
}

fn build_support_education_group(parent: &impl IsA<gtk4::Widget>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(t("Support Education"))
        .description(t("Culhalik is completely free and open-source (Apache-2.0). If you wish, you can support ÇYDD or Darüşşafaka by writing 'Culhalik' in the donation note."))
        .build();

    let cydd_sub = t("Online General Donation — Note: Culhalik");
    let dar_sub = t("Online Donation — Note: Culhalik");
    let web_label = t("Website");
    let donate_label = t("Donate");
    for (title, subtitle, home_url, donate_url) in [
        (
            "Çağdaş Yaşamı Destekleme Derneği (ÇYDD)",
            cydd_sub.as_str(),
            crate::config::CYDD_HOME_URL,
            crate::config::CYDD_DONATE_URL,
        ),
        (
            "Darüşşafaka Cemiyeti",
            dar_sub.as_str(),
            crate::config::DARUSSAFAKA_HOME_URL,
            crate::config::DARUSSAFAKA_DONATE_URL,
        ),
    ] {
        let row = adw::ActionRow::builder()
            .title(title)
            .subtitle(subtitle)
            .activatable(true)
            .build();
        let web_btn = gtk4::Button::builder()
            .label(&web_label)
            .valign(gtk4::Align::Center)
            .css_classes(["flat"])
            .tooltip_text(home_url)
            .build();
        let home_s = home_url.to_string();
        let win_home = parent.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
        web_btn.connect_clicked(move |_| {
            gtk4::UriLauncher::new(&home_s).launch(win_home.as_ref(), gtk4::gio::Cancellable::NONE, |_| {});
        });
        let donate_btn = gtk4::Button::builder()
            .label(&donate_label)
            .valign(gtk4::Align::Center)
            .css_classes(["suggested-action"])
            .tooltip_text(donate_url)
            .build();
        let url_s = donate_url.to_string();
        let win_opt = parent.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
        donate_btn.connect_clicked(move |_| {
            gtk4::UriLauncher::new(&url_s).launch(win_opt.as_ref(), gtk4::gio::Cancellable::NONE, |_| {});
        });
        let url_s2 = donate_url.to_string();
        let win_opt2 = parent.root().and_then(|r| r.downcast::<gtk4::Window>().ok());
        row.connect_activated(move |_| {
            gtk4::UriLauncher::new(&url_s2).launch(win_opt2.as_ref(), gtk4::gio::Cancellable::NONE, |_| {});
        });
        row.add_suffix(&web_btn);
        row.add_suffix(&donate_btn);
        group.add(&row);
    }
    group
}
