use crate::config;
use gettext::Catalog;
use once_cell::sync::Lazy;
use std::env;
use std::fs::File;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::RwLock;

include!(concat!(env!("OUT_DIR"), "/embedded_locales.rs"));

#[derive(Debug, Clone, Copy)]
pub struct LanguageOption {
    pub code: &'static str,
    pub native_name: &'static str,
}

pub const SUPPORTED_LANGUAGES: &[LanguageOption] = &[
    LanguageOption { code: "system", native_name: "System / Sistem" },
    LanguageOption { code: "tr", native_name: "Türkçe (Türkiye)" },
    LanguageOption { code: "tr_CY", native_name: "Türkçe (Kuzey Kıbrıs)" },
    LanguageOption { code: "az", native_name: "Azərbaycan türkcəsi" },
    LanguageOption { code: "ba", native_name: "Башҡортса (Başkurt Türkçesi)" },
    LanguageOption { code: "en_GB", native_name: "English (UK)" },
    LanguageOption { code: "en_US", native_name: "English (US)" },
    LanguageOption { code: "de", native_name: "Deutsch" },
    LanguageOption { code: "fr", native_name: "Français" },
    LanguageOption { code: "es", native_name: "Español" },
    LanguageOption { code: "ru", native_name: "Русский" },
];

struct I18nState {
    active_code: String,
    catalog: Option<Catalog>,
}

static STATE: Lazy<RwLock<I18nState>> = Lazy::new(|| {
    RwLock::new(I18nState {
        active_code: "tr".to_string(),
        catalog: None,
    })
});

pub fn init(preferred_lang: &str) {
    set_language(preferred_lang);
}

pub fn active_language_code() -> String {
    STATE
        .read()
        .map(|s| s.active_code.clone())
        .unwrap_or_else(|_| "tr".to_string())
}

pub fn set_language(preferred: &str) {
    let resolved = resolve_locale(preferred);
    let catalog = load_catalog_for(&resolved).or_else(|| {
        // Fallback from region-specific locale (e.g. tr_CY -> tr, en_GB -> en_US)
        resolved
            .split('_')
            .next()
            .and_then(load_catalog_for)
    });

    if let Ok(mut guard) = STATE.write() {
        guard.active_code = resolved;
        guard.catalog = catalog;
    }
}

fn resolve_locale(preferred: &str) -> String {
    if preferred != "system" && !preferred.is_empty() {
        return preferred.to_string();
    }

    let raw = env::var("LC_ALL")
        .or_else(|_| env::var("LC_MESSAGES"))
        .or_else(|_| env::var("LANGUAGE"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_else(|_| "tr".to_string());

    let first = raw.split(':').next().unwrap_or("tr");
    let cleaned = first.split('.').next().unwrap_or(first);
    let cleaned = cleaned.split('@').next().unwrap_or(cleaned);

    // Exact match against supported codes first
    for opt in SUPPORTED_LANGUAGES {
        if opt.code != "system" && opt.code.eq_ignore_ascii_case(cleaned) {
            return opt.code.to_string();
        }
    }

    // Prefix match (e.g. tr_TR -> tr, az_AZ -> az, de_DE -> de, en_AU -> en_GB)
    let prefix = cleaned.split('_').next().unwrap_or("en").to_lowercase();
    match prefix.as_str() {
        "tr" => "tr".to_string(),
        "az" => "az".to_string(),
        "ba" => "ba".to_string(),
        "de" => "de".to_string(),
        "fr" => "fr".to_string(),
        "es" => "es".to_string(),
        "ru" => "ru".to_string(),
        "en" => {
            if cleaned.to_ascii_uppercase().contains("GB")
                || cleaned.to_ascii_uppercase().contains("UK")
                || cleaned.to_ascii_uppercase().contains("AU")
            {
                "en_GB".to_string()
            } else {
                "en_US".to_string()
            }
        }
        _ => "en_US".to_string(),
    }
}

fn load_catalog_for(code: &str) -> Option<Catalog> {
    // 1. Check installed system / Flatpak locale directories first
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = config::LOCALEDIR {
        dirs.push(PathBuf::from(dir));
    }
    dirs.push(PathBuf::from("/app/share/locale"));
    dirs.push(PathBuf::from("/usr/local/share/locale"));
    dirs.push(PathBuf::from("/usr/share/locale"));

    for dir in dirs {
        let mo_path = dir
            .join(code)
            .join("LC_MESSAGES")
            .join(format!("{}.mo", config::GETTEXT_PACKAGE));
        if let Ok(file) = File::open(&mo_path)
            && let Ok(cat) = Catalog::parse(file)
        {
            return Some(cat);
        }
    }

    // 2. Fallback to embedded .mo compiled from po/*.po at build time
    for (embedded_code, bytes) in EMBEDDED_CATALOGS {
        if *embedded_code == code
            && let Ok(cat) = Catalog::parse(Cursor::new(*bytes))
        {
            return Some(cat);
        }
    }

    None
}

/// Translate a msgid using the active GNU gettext catalog.
pub fn t(msgid: &str) -> String {
    if let Ok(guard) = STATE.read()
        && let Some(ref cat) = guard.catalog
    {
        return cat.gettext(msgid).to_string();
    }
    msgid.to_string()
}

/// Translate a msgid with named placeholder replacements, e.g. `{line}`.
pub fn tf(msgid: &str, args: &[(&str, &str)]) -> String {
    let mut out = t(msgid);
    for (k, v) in args {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_locales_load_and_translate() {
        let codes = ["tr", "tr_CY", "az", "ba", "en_GB", "en_US", "de", "fr", "es", "ru"];
        for code in codes {
            set_language(code);
            assert_eq!(active_language_code(), code);
            let translated = t("Help");
            assert!(!translated.is_empty(), "Empty translation for {code}");
        }
        // Verify UK vs US spelling difference
        set_language("en_GB");
        let gb_color = t("Fill Color");
        let gb_major = t("Stress Majorization (major)");
        set_language("en_US");
        let us_color = t("Fill Color");
        let us_major = t("Stress Majorization (major)");
        assert_ne!(gb_color, us_color, "en_GB and en_US should preserve regional spelling");
        assert_ne!(gb_major, us_major, "en_GB and en_US should preserve regional majorisation spelling");

        // Verify Turkish translations for newly exposed Graphviz controls
        set_language("tr");
        assert_eq!(t("Orthogonal (ortho)"), "Dik Açılı (ortho)");
        assert_eq!(t("Triangulation (GTS)"), "Üçgenleme (GTS)");
        assert_eq!(t("Active Graphviz Plugins"), "Aktif Graphviz Eklentileri");
    }
}
