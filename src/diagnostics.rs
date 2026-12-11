use crate::renderer::graphviz::{
    GraphvizExecMode, build_graphviz_command, find_in_path, is_flatpak_sandbox, resolve_exec_mode,
};
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub const GRAPHVIZ_ENGINES: &[&str] = &[
    "dot",
    "neato",
    "fdp",
    "sfdp",
    "circo",
    "twopi",
    "osage",
    "patchwork",
];

#[derive(Debug, Clone)]
pub struct RuntimeDiagnostics {
    pub arch: String,
    pub is_flatpak: bool,
    pub flatpak_runtime: Option<String>,
    pub graphviz_version: Option<String>,
    pub graphviz_binary_path: Option<String>,
    pub available_engines: Vec<String>,
    pub triangulation_support: Option<bool>,
    pub graphviz_plugins: Vec<String>,
    pub gtk_version: String,
    pub adw_version: String,
    pub gnome_target_profile: String,
}

impl RuntimeDiagnostics {
    pub fn collect() -> Self {
        let arch = std::env::consts::ARCH.to_string();
        let is_flatpak = is_flatpak_sandbox();
        let flatpak_runtime = if Path::new("/.flatpak-info").exists() {
            fs::read_to_string("/.flatpak-info")
                .ok()
                .and_then(|content| {
                    content
                        .lines()
                        .find(|l| l.starts_with("runtime="))
                        .map(|l| l.trim_start_matches("runtime=").trim().to_string())
                })
        } else {
            None
        };

        let mode = resolve_exec_mode("dot");
        let graphviz_binary_path = match mode {
            GraphvizExecMode::Direct => find_in_path("dot"),
            GraphvizExecMode::FlatpakHostSpawn => host_which("dot")
                .map(|p| format!("{p} (host / flatpak-spawn)")),
        };

        let (mut ver_cmd, _) = build_graphviz_command("dot");
        let graphviz_version = ver_cmd
            .arg("-V")
            .output()
            .ok()
            .filter(|out| out.status.success())
            .and_then(|out| {
                let combined = format!(
                    "{}{}",
                    String::from_utf8_lossy(&out.stderr),
                    String::from_utf8_lossy(&out.stdout)
                );
                let trimmed = combined.trim().to_string();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed)
                }
            });

        let available_engines: Vec<String> = GRAPHVIZ_ENGINES
            .iter()
            .filter(|e| match mode {
                GraphvizExecMode::Direct => find_in_path(e).is_some(),
                GraphvizExecMode::FlatpakHostSpawn => host_which(e).is_some(),
            })
            .map(|e| e.to_string())
            .collect();

        let triangulation_support = if available_engines.iter().any(|e| e == "sfdp") {
            probe_triangulation()
        } else {
            None
        };

        let mut graphviz_plugins = if graphviz_version.is_some() {
            probe_graphviz_plugins()
        } else {
            Vec::new()
        };
        if triangulation_support == Some(true) && !graphviz_plugins.iter().any(|p| p == "gts") {
            graphviz_plugins.push("gts".to_string());
        }

        let gtk_version = format!(
            "{}.{}.{}",
            gtk4::major_version(),
            gtk4::minor_version(),
            gtk4::micro_version()
        );
        let adw_version = format!(
            "{}.{}.{}",
            adw::major_version(),
            adw::minor_version(),
            adw::micro_version()
        );

        let gnome_target_profile = if cfg!(feature = "gnome_50") {
            "GNOME 50+ (GTK 4.22 / libadwaita 1.9+)".to_string()
        } else {
            "GNOME 46–50+ (GTK 4.14+ / libadwaita 1.5+)".to_string()
        };

        Self {
            arch,
            is_flatpak,
            flatpak_runtime,
            graphviz_version,
            graphviz_binary_path,
            available_engines,
            triangulation_support,
            graphviz_plugins,
            gtk_version,
            adw_version,
            gnome_target_profile,
        }
    }

    pub fn debug_report(&self) -> String {
        let tri_str = match self.triangulation_support {
            Some(true) => "Enabled (GTS)",
            Some(false) => "Not available",
            None => "Unknown",
        };
        format!(
            "App ID: {}\nVersion: {}\nDomain: {}\nArchitecture: {}\nPackaging: {}{}\nGraphviz: {} ({})\nEngines: {}\nTriangulation: {}\nPlugins: {}\nGTK: {}\nlibadwaita: {}\nTarget Profile: {}\nLocale: {}",
            crate::config::APP_ID,
            crate::config::VERSION,
            crate::config::DOMAIN,
            self.arch,
            if self.is_flatpak { "Flatpak Sandbox" } else { "Native / Host System" },
            self.flatpak_runtime
                .as_deref()
                .map(|r| format!(" [{r}]"))
                .unwrap_or_default(),
            self.graphviz_version.as_deref().unwrap_or("Not found"),
            self.graphviz_binary_path.as_deref().unwrap_or("—"),
            if self.available_engines.is_empty() {
                "None".to_string()
            } else {
                self.available_engines.join(", ")
            },
            tri_str,
            if self.graphviz_plugins.is_empty() {
                "None".to_string()
            } else {
                self.graphviz_plugins.join(", ")
            },
            self.gtk_version,
            self.adw_version,
            self.gnome_target_profile,
            crate::i18n::active_language_code(),
        )
    }
}

fn probe_triangulation() -> Option<bool> {
    let (mut cmd, _) = build_graphviz_command("sfdp");
    let mut child = cmd
        .arg("-Tdot")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(
            b"graph { overlap=prism; a -- b; b -- c; c -- a; d -- a; d -- b; d -- c; }\n",
        );
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stderr = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
    Some(!stderr.contains("triangulation"))
}

fn probe_graphviz_plugins() -> Vec<String> {
    let (mut cmd, _) = build_graphviz_command("dot");
    let Ok(mut child) = cmd
        .arg("-v")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return Vec::new();
    };
    drop(child.stdin.take());
    let Ok(out) = child.wait_with_output() else {
        return Vec::new();
    };
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout)
    );
    parse_graphviz_plugins_from_verbose(&combined)
}

fn parse_graphviz_plugins_from_verbose(verbose_out: &str) -> Vec<String> {
    let mut render_tokens: BTreeSet<String> = BTreeSet::new();
    let mut device_tokens: BTreeSet<String> = BTreeSet::new();
    let mut loadimage_tokens: BTreeSet<String> = BTreeSet::new();

    for line in verbose_out.lines() {
        let trimmed = line.trim();
        if let Some((head, rest)) = trimmed.split_once(':') {
            let key = head.trim();
            let target = match key {
                "render" => Some(&mut render_tokens),
                "device" => Some(&mut device_tokens),
                "loadimage" => Some(&mut loadimage_tokens),
                _ => None,
            };
            if let Some(set) = target {
                for tok in rest.split_whitespace() {
                    set.insert(tok.to_ascii_lowercase());
                }
            }
        }
    }

    let mut plugins = Vec::new();
    if render_tokens.contains("cairo") {
        plugins.push("pangocairo".to_string());
    }
    if render_tokens.contains("gd") || device_tokens.contains("gif") {
        plugins.push("libgd".to_string());
    }
    if loadimage_tokens.contains("svg") {
        plugins.push("librsvg".to_string());
    }
    if device_tokens.contains("webp") {
        plugins.push("libwebp".to_string());
    }
    if device_tokens.contains("svgz") {
        plugins.push("svgz (zlib)".to_string());
    }
    if device_tokens.contains("kitty") || device_tokens.contains("kittyz") {
        plugins.push("kitty".to_string());
    }
    if device_tokens.contains("vt") {
        plugins.push("vt".to_string());
    }
    plugins
}

fn host_which(name: &str) -> Option<String> {
    let out = Command::new("flatpak-spawn")
        .args(["--host", "which", name])
        .output()
        .ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphviz_engines_include_osage_and_patchwork() {
        assert!(GRAPHVIZ_ENGINES.contains(&"osage"));
        assert!(GRAPHVIZ_ENGINES.contains(&"patchwork"));
        assert_eq!(GRAPHVIZ_ENGINES.len(), 8);
    }

    #[test]
    fn parses_plugins_from_dot_verbose_output() {
        let sample = r#"
    render	:  cairo dot fig gd ps svg
    layout	:  circo dot fdp neato osage patchwork sfdp twopi
    device	:  eps gif kitty pdf png ps svg svgz vt webp
    loadimage	:  (lib) eps gd gif png ps svg webp
"#;
        let plugins = parse_graphviz_plugins_from_verbose(sample);
        assert_eq!(
            plugins,
            vec![
                "pangocairo",
                "libgd",
                "librsvg",
                "libwebp",
                "svgz (zlib)",
                "kitty",
                "vt"
            ]
        );
    }

    #[test]
    fn live_probe_detects_local_graphviz_plugins_and_triangulation() {
        let plugins = probe_graphviz_plugins();
        assert!(plugins.iter().any(|p| p == "pangocairo"));
        assert_eq!(probe_triangulation(), Some(true));
    }
}
