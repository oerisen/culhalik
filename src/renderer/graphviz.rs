use once_cell::sync::Lazy;
use regex::Regex;
use std::env;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct RenderSuccess {
    pub bytes: Vec<u8>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone)]
pub struct RenderError {
    pub line: Option<usize>,
    pub message: String,
    pub binary_missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphvizExecMode {
    Direct,
    FlatpakHostSpawn,
}

static RE_LINE_NUM: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)line\s+(\d+)").expect("valid line regex"));

pub fn sanitize_engine(engine: &str) -> &'static str {
    match engine {
        "neato" => "neato",
        "fdp" => "fdp",
        "sfdp" => "sfdp",
        "circo" => "circo",
        "twopi" => "twopi",
        "osage" => "osage",
        "patchwork" => "patchwork",
        _ => "dot",
    }
}

pub fn is_flatpak_sandbox() -> bool {
    Path::new("/.flatpak-info").exists() || env::var_os("FLATPAK_ID").is_some()
}

pub fn find_in_path(name: &str) -> Option<String> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate.display().to_string());
        }
    }
    None
}

use std::sync::RwLock;

static SOURCE_PREF: Lazy<RwLock<String>> = Lazy::new(|| RwLock::new("auto".to_string()));

pub fn set_source_preference(pref: &str) {
    if let Ok(mut guard) = SOURCE_PREF.write() {
        *guard = match pref {
            "host" => "host".to_string(),
            "bundled" => "bundled".to_string(),
            _ => "auto".to_string(),
        };
    }
}

pub fn source_preference() -> String {
    SOURCE_PREF
        .read()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "auto".to_string())
}

/// Decides whether to invoke Graphviz directly in the current environment or
/// delegate to the host system via `flatpak-spawn --host` when running inside
/// a Flatpak sandbox.
pub fn resolve_exec_mode(engine: &str) -> GraphvizExecMode {
    let bin = sanitize_engine(engine);
    let pref = source_preference();
    let can_host_spawn = is_flatpak_sandbox() && find_in_path("flatpak-spawn").is_some();

    match pref.as_str() {
        "host" if can_host_spawn => GraphvizExecMode::FlatpakHostSpawn,
        "bundled" => GraphvizExecMode::Direct,
        _ => {
            if find_in_path(bin).is_some() {
                GraphvizExecMode::Direct
            } else if can_host_spawn {
                GraphvizExecMode::FlatpakHostSpawn
            } else {
                GraphvizExecMode::Direct
            }
        }
    }
}

pub fn build_graphviz_command(engine: &str) -> (Command, GraphvizExecMode) {
    let bin = sanitize_engine(engine);
    let mode = resolve_exec_mode(bin);
    let cmd = match mode {
        GraphvizExecMode::Direct => Command::new(bin),
        GraphvizExecMode::FlatpakHostSpawn => {
            let mut c = Command::new("flatpak-spawn");
            c.arg("--host").arg(bin);
            c
        }
    };
    (cmd, mode)
}

pub fn render_dot(source: &str, engine: &str, format: &str) -> Result<RenderSuccess, RenderError> {
    let bin = sanitize_engine(engine);
    let fmt = match format {
        "png" => "png",
        "pdf" => "pdf",
        _ => "svg",
    };

    let started = Instant::now();
    let (mut cmd, _mode) = build_graphviz_command(bin);
    cmd.arg(format!("-T{fmt}"));
    // Graphviz's native SVG writer scales <g id="graph0"> by dpi/72 without
    // scaling viewBox, which clips diagrams that declare dpi=300 / dpi=150.
    // Force 72 DPI for vector SVG preview while preserving user dpi for PNG/PDF.
    if fmt == "svg" {
        cmd.arg("-Gdpi=72");
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| RenderError {
            line: None,
            message: format!("Graphviz ({bin}) could not be launched: {err}"),
            binary_missing: err.kind() == std::io::ErrorKind::NotFound,
        })?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(source.as_bytes());
    }

    let output = child.wait_with_output().map_err(|err| RenderError {
        line: None,
        message: format!("Graphviz process error: {err}"),
        binary_missing: false,
    })?;

    let elapsed_ms = started.elapsed().as_millis() as u64;

    if output.status.success() && !output.stdout.is_empty() {
        Ok(RenderSuccess {
            bytes: output.stdout,
            elapsed_ms,
        })
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let line = RE_LINE_NUM
            .captures(&stderr)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<usize>().ok());
        let binary_missing = output.status.code() == Some(127)
            || stderr.contains("Failed to execute child process")
            || stderr.contains("No such file or directory");
        let cleaned = stderr
            .lines()
            .next()
            .unwrap_or("Graphviz syntax error")
            .replace("Error: <stdin>: ", "");
        Err(RenderError {
            line,
            message: cleaned,
            binary_missing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_valid_dot_to_svg() {
        let res = render_dot("digraph T { a [label=\"Merhaba\"]; a -> b; }", "dot", "svg")
            .expect("Graphviz dot should render SVG");
        let svg = String::from_utf8_lossy(&res.bytes);
        assert!(svg.contains("<svg"));
        assert!(svg.contains("Merhaba"));
    }

    #[test]
    fn parses_error_line_from_invalid_dot() {
        let err = render_dot("digraph T {\n  a -> ;\n}\n", "dot", "svg")
            .expect_err("Invalid DOT should fail");
        assert_eq!(err.line, Some(2));
        assert!(!err.binary_missing);
    }

    #[test]
    fn renders_osage_and_patchwork_engines_to_svg() {
        assert_eq!(sanitize_engine("osage"), "osage");
        assert_eq!(sanitize_engine("patchwork"), "patchwork");

        let osage_svg = render_dot(
            "digraph G { subgraph cluster_a { a -> b; } subgraph cluster_b { c -> d; } }",
            "osage",
            "svg",
        )
        .expect("osage should render SVG");
        assert!(String::from_utf8_lossy(&osage_svg.bytes).contains("<svg"));

        let patchwork_svg = render_dot(
            "graph G { a [area=2]; b [area=1]; c [area=3]; }",
            "patchwork",
            "svg",
        )
        .expect("patchwork should render SVG");
        assert!(String::from_utf8_lossy(&patchwork_svg.bytes).contains("<svg"));
    }
}
