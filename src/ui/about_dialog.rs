use crate::config;
use crate::diagnostics::RuntimeDiagnostics;
use crate::i18n::t;
use adw::prelude::*;

pub fn show(parent: &impl IsA<gtk4::Widget>) {
    let diag = RuntimeDiagnostics::collect();
    let dialog = adw::AboutDialog::builder()
        .application_name(config::APP_NAME)
        .application_icon(config::APP_ID)
        .version(config::VERSION)
        .developer_name("İbrahim Özgür ERİŞEN (Kod: Gemini / Antigravity)")
        .website(config::WEBSITE_URL)
        .issue_url(config::ISSUE_URL)
        .comments(t("Modern GNOME 50+ Graphviz DOT editor with live preview, multilingual support, and visual drawing assistance."))
        .copyright("© 2026 İbrahim Özgür ERİŞEN")
        .license_type(gtk4::License::Apache20)
        .developers(config::DEVELOPERS.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        .designers(config::DESIGNERS.iter().map(|s| s.to_string()).collect::<Vec<_>>())
        .translator_credits(config::TRANSLATORS_CREDIT)
        .debug_info(diag.debug_report())
        .debug_info_filename("culhalik-debug-info.txt")
        .build();

    dialog.add_link("GitHub (oerisen/culhalik)", config::REPO_URL);
    dialog.add_link("ÇYDD — Website (EN)", config::CYDD_HOME_URL);
    dialog.add_link(&t("Donate: ÇYDD (Note: Culhalik)"), config::CYDD_DONATE_URL);
    dialog.add_link("Darüşşafaka — Website (EN)", config::DARUSSAFAKA_HOME_URL);
    dialog.add_link(&t("Donate: Darüşşafaka (Note: Culhalik)"), config::DARUSSAFAKA_DONATE_URL);
    dialog.present(Some(parent));
}
