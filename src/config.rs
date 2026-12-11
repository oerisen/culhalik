pub const APP_ID: &str = match option_env!("CULHALIK_APP_ID") {
    Some(id) => id,
    None => "io.github.oerisen.Culhalik",
};

pub const APP_NAME: &str = "Culhalik";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DOMAIN: &str = "github.com/oerisen/culhalik";
pub const WEBSITE_URL: &str = "https://github.com/oerisen/culhalik";
pub const REPO_URL: &str = "https://github.com/oerisen/culhalik";
pub const ISSUE_URL: &str = "https://github.com/oerisen/culhalik/issues";
pub const CYDD_HOME_URL: &str = "https://www.cydd.org.tr/pages/about-us-2/";
pub const CYDD_DONATE_URL: &str = "https://fonzip.com/cydd/genel-bagis";
pub const DARUSSAFAKA_HOME_URL: &str = "https://www.darussafaka.org/en";
pub const DARUSSAFAKA_DONATE_URL: &str = "https://www.darussafaka.org/en/donation/donation";
pub const GETTEXT_PACKAGE: &str = "culhalik";

pub const LOCALEDIR: Option<&str> = option_env!("CULHALIK_LOCALEDIR");

pub const DEVELOPERS: &[&str] = &[
    "İbrahim Özgür ERİŞEN (Proje Sahibi ve Bakım) https://github.com/oerisen",
    "Gemini / Antigravity (Google — Kod Yazarı)",
];

pub const DESIGNERS: &[&str] = &[
    "İbrahim Özgür ERİŞEN (Ürün & HCI Vizyonu)",
    "Antigravity (GNOME HIG & Arayüz Tasarımı)",
];

pub const TRANSLATORS_CREDIT: &str = "\
Türkçe (TR) & Kuzey Kıbrıs Türkçesi (tr_CY): İbrahim Özgür ERİŞEN & Antigravity\n\
Azərbaycan dili (az) & Башҡортса (ba): Antigravity\n\
English (US & UK), Deutsch, Français, Español, Русский: Antigravity";
