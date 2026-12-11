use crate::dot::parser::{DotHeaderKind, format_attrs, parse_dot};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::BTreeMap;

static RE_HEADER_KW: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)^(?:strict\s+)?(?:digraph|graph)\b"#).expect("valid header kw regex")
});

static RE_RANKDIR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)\brankdir\s*=\s*(?:"[^"]*"|[A-Za-z]+)"#).expect("valid rankdir regex")
});

pub fn quote_id_if_needed(id: &str) -> String {
    if !id.is_empty()
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !id.chars().next().unwrap_or('a').is_ascii_digit()
    {
        id.to_string()
    } else {
        format!("\"{}\"", id.replace('"', "\\\""))
    }
}

pub fn next_unique_node_id(src: &str, prefix: &str) -> String {
    let parsed = parse_dot(src);
    let mut seq = 1usize;
    loop {
        let candidate = format!("{prefix}_{seq}");
        if parsed.find_node(&candidate).is_none() {
            return candidate;
        }
        seq += 1;
    }
}

fn find_insertion_index(lines: &[String], cursor_line: usize, parsed: &crate::dot::parser::ParsedDot) -> (usize, String) {
    let scopes = parsed.active_scopes_for_line(cursor_line);
    if let Some(innermost) = scopes.first() {
        let end_idx = innermost.end_line.saturating_sub(1).min(lines.len());
        let indent = "  ".repeat(scopes.len());
        return (end_idx, indent);
    }
    if let Some(pos) = lines.iter().rposition(|l| l.contains('}')) {
        return (pos, "  ".to_string());
    }
    (lines.len(), "  ".to_string())
}

pub fn insert_node_in_scope(
    src: &str,
    cursor_line: usize,
    node_id: &str,
    label: &str,
    shape: &str,
    style: &str,
) -> String {
    let parsed = parse_dot(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    let (idx, indent) = find_insertion_index(&lines, cursor_line, &parsed);

    let mut attrs = BTreeMap::new();
    attrs.insert("label".to_string(), label.to_string());
    if !shape.is_empty() {
        attrs.insert("shape".to_string(), shape.to_string());
    }
    if !style.is_empty() && style != "solid" {
        attrs.insert("style".to_string(), style.to_string());
    }

    let stmt = format!("{indent}{}{};", quote_id_if_needed(node_id), format_attrs(&attrs));
    lines.insert(idx, stmt);
    format!("{}\n", lines.join("\n"))
}

pub fn insert_edge_in_scope(
    src: &str,
    cursor_line: usize,
    from: &str,
    to: &str,
    label: Option<&str>,
) -> String {
    let parsed = parse_dot(src);
    let op = if parsed.is_undirected { "--" } else { "->" };
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    let (idx, indent) = find_insertion_index(&lines, cursor_line, &parsed);

    let mut attrs = BTreeMap::new();
    if let Some(lbl) = label
        && !lbl.is_empty()
    {
        attrs.insert("label".to_string(), lbl.to_string());
    }

    let stmt = format!(
        "{indent}{} {op} {}{};",
        quote_id_if_needed(from),
        quote_id_if_needed(to),
        format_attrs(&attrs)
    );
    lines.insert(idx, stmt);
    format!("{}\n", lines.join("\n"))
}

pub fn patch_node_attributes(
    src: &str,
    node_id: &str,
    label: &str,
    shape: &str,
    style: &str,
    fillcolor: &str,
    fontcolor: &str,
) -> String {
    let parsed = parse_dot(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    let existing = parsed.find_node(node_id);

    let mut attrs = existing.map(|n| n.attrs.clone()).unwrap_or_default();
    attrs.insert("label".to_string(), label.to_string());
    if !shape.is_empty() {
        attrs.insert("shape".to_string(), shape.to_string());
    }

    if !fillcolor.is_empty() {
        attrs.insert("fillcolor".to_string(), fillcolor.to_string());
        if !fontcolor.is_empty() {
            attrs.insert("fontcolor".to_string(), fontcolor.to_string());
        } else {
            attrs.remove("fontcolor");
        }
        let merged_style = match style {
            "rounded" => "filled,rounded".to_string(),
            "dashed" => "filled,dashed".to_string(),
            _ => "filled".to_string(),
        };
        attrs.insert("style".to_string(), merged_style);
    } else {
        attrs.remove("fillcolor");
        attrs.remove("fontcolor");
        if style.is_empty() || style == "solid" {
            attrs.remove("style");
        } else {
            attrs.insert("style".to_string(), style.to_string());
        }
    }

    if let Some(node) = existing {
        let line_idx = node.line.saturating_sub(1);
        if let Some(orig_line) = lines.get(line_idx) {
            let indent: String = orig_line.chars().take_while(|c| c.is_whitespace()).collect();
            let stmt = format!(
                "{}{}{};",
                if indent.is_empty() { "  " } else { &indent },
                quote_id_if_needed(node_id),
                format_attrs(&attrs)
            );
            // If node was implicitly declared on an edge line, insert explicit declaration instead of overwriting edge
            if orig_line.contains("->") || orig_line.contains("--") {
                lines.insert(line_idx, stmt);
            } else {
                lines[line_idx] = stmt;
            }
            return format!("{}\n", lines.join("\n"));
        }
    }

    let (idx, indent) = find_insertion_index(&lines, 1, &parsed);
    let stmt = format!("{indent}{}{};", quote_id_if_needed(node_id), format_attrs(&attrs));
    lines.insert(idx, stmt);
    format!("{}\n", lines.join("\n"))
}

pub fn patch_edge_attributes(
    src: &str,
    from: &str,
    to: &str,
    label: &str,
    style: &str,
) -> String {
    let parsed = parse_dot(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    if let Some(edge) = parsed.find_edge(from, to) {
        let line_idx = edge.line.saturating_sub(1);
        if let Some(orig_line) = lines.get(line_idx) {
            let indent: String = orig_line.chars().take_while(|c| c.is_whitespace()).collect();
            let mut attrs = edge.attrs.clone();
            if label.is_empty() {
                attrs.remove("label");
            } else {
                attrs.insert("label".to_string(), label.to_string());
            }
            if style.is_empty() || style == "solid" {
                attrs.remove("style");
            } else {
                attrs.insert("style".to_string(), style.to_string());
            }
            lines[line_idx] = format!(
                "{}{} {} {}{};",
                if indent.is_empty() { "  " } else { &indent },
                quote_id_if_needed(&edge.from),
                edge.op,
                quote_id_if_needed(&edge.to),
                format_attrs(&attrs)
            );
            return format!("{}\n", lines.join("\n"));
        }
    }
    src.to_string()
}

pub fn delete_node(src: &str, node_id: &str) -> String {
    let parsed = parse_dot(src);
    let mut lines_to_remove: Vec<usize> = Vec::new();
    if let Some(n) = parsed.find_node(node_id) {
        lines_to_remove.push(n.line);
    }
    for e in &parsed.edges {
        if e.from == node_id || e.to == node_id {
            lines_to_remove.push(e.line);
        }
    }
    let kept: Vec<&str> = src
        .lines()
        .enumerate()
        .filter(|(idx, _)| !lines_to_remove.contains(&(idx + 1)))
        .map(|(_, l)| l)
        .collect();
    format!("{}\n", kept.join("\n"))
}

pub fn delete_edge(src: &str, from: &str, to: &str) -> String {
    let parsed = parse_dot(src);
    if let Some(edge) = parsed.find_edge(from, to) {
        let kept: Vec<&str> = src
            .lines()
            .enumerate()
            .filter(|(idx, _)| idx + 1 != edge.line)
            .map(|(_, l)| l)
            .collect();
        return format!("{}\n", kept.join("\n"));
    }
    src.to_string()
}

pub fn patch_graph_style(
    src: &str,
    bgcolor: &str,
    fontname: &str,
    fontsize: u32,
) -> String {
    let parsed = parse_dot(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    let is_dark_bg = bgcolor.eq_ignore_ascii_case("#1e293b")
        || bgcolor.eq_ignore_ascii_case("#242424")
        || bgcolor.eq_ignore_ascii_case("#0f172a");

    let mut graph_attrs = parsed.graph_style.graph_attrs.clone();
    if !bgcolor.is_empty() && bgcolor != "transparent" {
        graph_attrs.insert("bgcolor".to_string(), bgcolor.to_string());
    } else {
        graph_attrs.remove("bgcolor");
    }
    if !fontname.is_empty() {
        graph_attrs.insert("fontname".to_string(), fontname.to_string());
    }
    graph_attrs.insert("fontsize".to_string(), fontsize.to_string());
    if is_dark_bg {
        graph_attrs.insert("fontcolor".to_string(), "#f6f5f4".to_string());
        graph_attrs.insert("color".to_string(), "#64748b".to_string());
    } else if graph_attrs
        .get("fontcolor")
        .is_some_and(|c| c.eq_ignore_ascii_case("#f6f5f4"))
    {
        graph_attrs.remove("fontcolor");
        graph_attrs.remove("color");
    }

    let mut node_attrs = parsed.graph_style.node_default_attrs.clone();
    if !fontname.is_empty() {
        node_attrs.insert("fontname".to_string(), fontname.to_string());
    }
    node_attrs.insert("fontsize".to_string(), fontsize.to_string());
    if is_dark_bg {
        node_attrs.insert("color".to_string(), "#94a3b8".to_string());
        node_attrs.insert("fontcolor".to_string(), "#f6f5f4".to_string());
    } else if node_attrs
        .get("fontcolor")
        .is_some_and(|c| c.eq_ignore_ascii_case("#f6f5f4"))
    {
        node_attrs.remove("color");
        node_attrs.remove("fontcolor");
    }

    let mut edge_attrs = parsed.graph_style.edge_default_attrs.clone();
    if !fontname.is_empty() {
        edge_attrs.insert("fontname".to_string(), fontname.to_string());
    }
    edge_attrs.insert(
        "fontsize".to_string(),
        fontsize.saturating_sub(1).max(9).to_string(),
    );
    if is_dark_bg {
        edge_attrs.insert("color".to_string(), "#94a3b8".to_string());
        edge_attrs.insert("fontcolor".to_string(), "#e2e8f0".to_string());
    } else if edge_attrs
        .get("fontcolor")
        .is_some_and(|c| c.eq_ignore_ascii_case("#e2e8f0"))
    {
        edge_attrs.remove("color");
        edge_attrs.remove("fontcolor");
    }

    let graph_stmt = format!("  graph{};", format_attrs(&graph_attrs));
    let node_stmt = format!("  node{};", format_attrs(&node_attrs));
    let edge_stmt = format!("  edge{};", format_attrs(&edge_attrs));

    let open_idx = lines.iter().position(|l| l.contains('{')).unwrap_or(0);

    // Update or insert graph[...]
    if let Some(gl) = parsed.graph_style.graph_line {
        lines[gl - 1] = graph_stmt;
    } else {
        lines.insert(open_idx + 1, graph_stmt);
    }

    // Re-parse line numbers after potential insert
    let reparsed = parse_dot(&lines.join("\n"));
    if let Some(nl) = reparsed.graph_style.node_default_line {
        lines[nl - 1] = node_stmt;
    } else {
        let after_graph = reparsed
            .graph_style
            .graph_line
            .unwrap_or(open_idx + 1);
        lines.insert(after_graph, node_stmt);
    }

    let reparsed2 = parse_dot(&lines.join("\n"));
    if let Some(el) = reparsed2.graph_style.edge_default_line {
        lines[el - 1] = edge_stmt;
    } else {
        let after_node = reparsed2
            .graph_style
            .node_default_line
            .unwrap_or(open_idx + 2);
        lines.insert(after_node, edge_stmt);
    }

    format!("{}\n", lines.join("\n"))
}

fn standalone_top_level_attr_key(line: &str) -> Option<String> {
    let clean = line.trim();
    if clean.is_empty()
        || clean.starts_with("//")
        || clean.starts_with("/*")
        || clean.contains('[')
        || clean.contains("->")
        || clean.contains("--")
        || clean.contains('{')
        || clean.contains('}')
    {
        return None;
    }
    let body = clean.split("//").next().unwrap_or(clean).trim();
    let attrs = crate::dot::parser::parse_attrs(body);
    if attrs.len() == 1 {
        attrs.keys().next().cloned()
    } else {
        None
    }
}

fn top_level_line_depths(lines: &[String]) -> Vec<usize> {
    let mut depths = Vec::with_capacity(lines.len());
    let mut depth = 0usize;
    let mut in_block_comment = false;

    for line in lines {
        depths.push(depth);
        let mut in_quotes = false;
        let mut prev_bs = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if in_block_comment {
                if c == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    in_block_comment = false;
                }
                continue;
            }
            if c == '"' && !prev_bs {
                in_quotes = !in_quotes;
                prev_bs = false;
                continue;
            }
            prev_bs = in_quotes && c == '\\' && !prev_bs;
            if in_quotes {
                continue;
            }
            if c == '/' && chars.peek() == Some(&'/') {
                break;
            }
            if c == '/' && chars.peek() == Some(&'*') {
                chars.next();
                in_block_comment = true;
                continue;
            }
            if c == '{' {
                depth += 1;
            } else if c == '}' {
                depth = depth.saturating_sub(1);
            }
        }
    }
    depths
}

fn format_standalone_attr(indent: &str, key: &str, val: &str) -> String {
    let needs_quotes = !val.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if needs_quotes {
        format!("{indent}{key}=\"{}\";", val.replace('"', "\\\""))
    } else {
        format!("{indent}{key}={val};")
    }
}

/// Surgically sets or clears top-level Graphviz layout/routing attributes
/// (`splines`, `overlap`, `mode`) without disturbing unrelated graph, node,
/// or edge styles, comments, or clusters.
pub fn patch_graph_layout_options(
    src: &str,
    splines: &str,
    overlap: &str,
    mode: &str,
) -> String {
    let parsed = parse_dot(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    if lines.is_empty() {
        return src.to_string();
    }

    let targets = [("splines", splines), ("overlap", overlap), ("mode", mode)];

    if let Some(gl) = parsed.graph_style.graph_line {
        let mut attrs = parsed.graph_style.graph_attrs.clone();
        for (key, val) in targets {
            if val.is_empty() {
                attrs.remove(key);
            } else {
                attrs.insert(key.to_string(), val.to_string());
            }
        }

        let line_idx = gl.saturating_sub(1);
        let indent: String = lines
            .get(line_idx)
            .map(|l| l.chars().take_while(|c| c.is_whitespace()).collect())
            .filter(|s: &String| !s.is_empty())
            .unwrap_or_else(|| "  ".to_string());

        if attrs.is_empty() {
            lines.remove(line_idx);
        } else {
            lines[line_idx] = format!("{indent}graph{};", format_attrs(&attrs));
        }

        // Remove any conflicting standalone top-level splines/overlap/mode lines
        let depths = top_level_line_depths(&lines);
        let kept: Vec<String> = lines
            .into_iter()
            .enumerate()
            .filter(|(idx, line)| {
                if depths.get(*idx).copied().unwrap_or(0) != 1 {
                    return true;
                }
                match standalone_top_level_attr_key(line).as_deref() {
                    Some("splines" | "overlap" | "mode") => false,
                    _ => true,
                }
            })
            .map(|(_, l)| l)
            .collect();
        return format!("{}\n", kept.join("\n"));
    }

    // No `graph [...]` block: update, insert, or remove standalone top-level assignments
    let open_idx = lines.iter().position(|l| l.contains('{')).unwrap_or(0);
    let default_indent = lines
        .get(open_idx + 1)
        .map(|l| l.chars().take_while(|c| c.is_whitespace()).collect::<String>())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "  ".to_string());

    let mut handled = [false; 3];
    let depths = top_level_line_depths(&lines);
    let mut new_lines: Vec<String> = Vec::with_capacity(lines.len() + 3);

    for (idx, line) in lines.into_iter().enumerate() {
        if depths.get(idx).copied().unwrap_or(0) == 1
            && let Some(key) = standalone_top_level_attr_key(&line)
            && let Some(pos) = targets.iter().position(|(k, _)| *k == key.as_str())
        {
            let val = targets[pos].1;
            if !val.is_empty() && !handled[pos] {
                let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
                let ind = if indent.is_empty() {
                    default_indent.as_str()
                } else {
                    indent.as_str()
                };
                new_lines.push(format_standalone_attr(ind, targets[pos].0, val));
            }
            handled[pos] = true;
            continue;
        }
        new_lines.push(line);
    }

    let insert_base = (open_idx + 1).min(new_lines.len());
    let mut offset = 0usize;
    for (pos, (key, val)) in targets.iter().enumerate() {
        if !handled[pos] && !val.is_empty() {
            new_lines.insert(
                insert_base + offset,
                format_standalone_attr(&default_indent, key, val),
            );
            offset += 1;
        }
    }

    format!("{}\n", new_lines.join("\n"))
}

pub fn fix_missing_braces(src: &str) -> String {
    let parsed = parse_dot(src);
    if parsed.missing_close_braces == 0 {
        return src.to_string();
    }
    let mut out = src.trim_end().to_string();
    for _ in 0..parsed.missing_close_braces {
        out.push_str("\n}");
    }
    out.push('\n');
    out
}

/// Converts the top-level graph header (`digraph`, `graph`, `strict digraph`, `strict graph`)
/// and all edge operators (`->` <-> `--`) outside string literals and comments.
pub fn convert_graph_kind(src: &str, target: DotHeaderKind) -> String {
    let mut out = String::with_capacity(src.len() + 16);
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut in_line_comment = false;
    let mut in_block_comment = false;
    let mut in_html_comment = false;
    let mut in_quotes = false;
    let mut prev_bs = false;
    let mut replaced_header = false;

    while i < len {
        let rest = &src[i..];

        if in_line_comment {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            if ch == '\n' {
                in_line_comment = false;
            }
            i += ch.len_utf8();
            continue;
        }

        if in_block_comment {
            if rest.starts_with("*/") {
                out.push_str("*/");
                i += 2;
                in_block_comment = false;
            } else {
                let ch = rest.chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }

        if in_html_comment {
            if rest.starts_with("-->") {
                out.push_str("-->");
                i += 3;
                in_html_comment = false;
            } else {
                let ch = rest.chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
            continue;
        }

        if in_quotes {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            if ch == '"' && !prev_bs {
                in_quotes = false;
                prev_bs = false;
            } else {
                prev_bs = ch == '\\' && !prev_bs;
            }
            i += ch.len_utf8();
            continue;
        }

        if rest.starts_with("//") {
            out.push_str("//");
            i += 2;
            in_line_comment = true;
            continue;
        }

        if rest.starts_with("/*") {
            out.push_str("/*");
            i += 2;
            in_block_comment = true;
            continue;
        }

        if rest.starts_with("<!--") {
            out.push_str("<!--");
            i += 4;
            in_html_comment = true;
            continue;
        }

        if rest.starts_with('"') {
            out.push('"');
            i += 1;
            in_quotes = true;
            prev_bs = false;
            continue;
        }

        // Replace top-level graph header keyword once (respecting word boundaries and skipping `graph [...]`)
        if !replaced_header {
            let prev_is_word = i > 0
                && src[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if !prev_is_word
                && let Some(m) = RE_HEADER_KW.find(rest)
            {
                let after = &rest[m.end()..];
                let next_non_ws = after.chars().find(|c| !c.is_whitespace());
                if next_non_ws != Some('[') {
                    out.push_str(target.keyword());
                    i += m.end();
                    replaced_header = true;
                    continue;
                }
            }
        }

        // Convert edge operators cleanly outside quotes and comments
        if target.is_undirected() && rest.starts_with("->") {
            out.push_str("--");
            i += 2;
            continue;
        }
        if !target.is_undirected() && rest.starts_with("--") {
            out.push_str("->");
            i += 2;
            continue;
        }

        let ch = rest.chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    if !replaced_header {
        let body = out.trim();
        if body.is_empty() {
            return format!("{} G {{\n  a {} b;\n}}\n", target.keyword(), target.edge_op());
        }
        let indented = body
            .lines()
            .map(|l| format!("  {l}"))
            .collect::<Vec<_>>()
            .join("\n");
        return format!("{} G {{\n{indented}\n}}\n", target.keyword());
    }

    out
}

/// Applies the hierarchical Tree profile: directed `digraph` + top-to-bottom `rankdir=TB`.
pub fn apply_tree_profile(src: &str) -> String {
    let converted = convert_graph_kind(src, DotHeaderKind::Digraph);
    let mut lines: Vec<String> = converted.lines().map(ToString::to_string).collect();
    let mut replaced_rankdir = false;
    let mut in_block_comment = false;

    for line in &mut lines {
        let trimmed = line.trim_start();
        if in_block_comment {
            if trimmed.contains("*/") {
                in_block_comment = false;
            }
            continue;
        }
        if trimmed.starts_with("/*") && !trimmed.contains("*/") {
            in_block_comment = true;
            continue;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        if RE_RANKDIR.is_match(line) {
            *line = RE_RANKDIR.replace(line, "rankdir=TB").to_string();
            replaced_rankdir = true;
            break;
        }
    }

    if !replaced_rankdir {
        let open_idx = lines.iter().position(|l| l.contains('{')).unwrap_or(0);
        let insert_at = (open_idx + 1).min(lines.len());
        lines.insert(insert_at, "  rankdir=TB;".to_string());
    }

    format!("{}\n", lines.join("\n"))
}

/// Applies the DAG profile: `strict digraph` + directed cycle detection.
pub fn apply_dag_profile(src: &str) -> (String, Option<(String, String)>) {
    let converted = convert_graph_kind(src, DotHeaderKind::StrictDigraph);
    let parsed = parse_dot(&converted);
    let cycle = parsed.detect_directed_cycle();
    (converted, cycle)
}

pub fn next_unique_cluster_id(src: &str) -> String {
    let parsed = parse_dot(src);
    let mut seq = 1usize;
    loop {
        let candidate = format!("cluster_{seq}");
        let exists_in_blocks = parsed
            .blocks
            .iter()
            .any(|b| b.cluster_id.as_deref() == Some(candidate.as_str()));
        if !exists_in_blocks && !src.contains(&candidate) {
            return candidate;
        }
        seq += 1;
    }
}

pub fn insert_subgraph_in_scope(src: &str, cursor_line: usize, title: &str) -> String {
    let parsed = parse_dot(src);
    let cluster_id = next_unique_cluster_id(src);
    let mut lines: Vec<String> = src.lines().map(ToString::to_string).collect();
    let (idx, indent) = find_insertion_index(&lines, cursor_line, &parsed);
    let escaped_title = title.replace('"', "\\\"");
    let block = vec![
        format!("{indent}subgraph {cluster_id} {{"),
        format!("{indent}  label=\"{escaped_title}\";"),
        format!("{indent}}}"),
    ];
    for (offset, line) in block.into_iter().enumerate() {
        lines.insert(idx + offset, line);
    }
    format!("{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patches_node_and_preserves_comments() {
        let src = "// Kullanıcı yorumu\ndigraph G {\n  a [label=\"A\", shape=box];\n  a -> b;\n}\n";
        let updated = patch_node_attributes(src, "a", "Başlangıç", "diamond", "rounded", "#dbeafe", "#1e3a8a");
        assert!(updated.contains("// Kullanıcı yorumu"));
        assert!(updated.contains("label=\"Başlangıç\""));
        assert!(updated.contains("shape=diamond"));
        assert!(updated.contains("fillcolor=\"#dbeafe\""));
        assert!(updated.contains("a -> b;"));
    }

    #[test]
    fn fixes_unclosed_braces_cleanly() {
        let broken = "digraph G {\n  subgraph cluster_x {\n    a -> b;\n";
        let fixed = fix_missing_braces(broken);
        let parsed = parse_dot(&fixed);
        assert_eq!(parsed.missing_close_braces, 0);
    }

    #[test]
    fn inserts_edge_using_correct_operator() {
        let undirected = "graph U {\n  a;\n  b;\n}\n";
        let res = insert_edge_in_scope(undirected, 2, "a", "b", Some("bağ"));
        assert!(res.contains("a -- b [label=\"bağ\"];"));
    }

    #[test]
    fn converts_graph_kinds_preserving_comments_and_quotes() {
        let src = "// Yorum: a -> b bozulmamalı\n/* çok satırlı\n   digraph -> yorum */\ndigraph Akis {\n  graph [bgcolor=\"#ffffff\"];\n  a [label=\"x -> y -- z\"];\n  a -> b -> c;\n}\n";
        let undirected = convert_graph_kind(src, DotHeaderKind::StrictGraph);
        assert!(undirected.contains("// Yorum: a -> b bozulmamalı"));
        assert!(undirected.contains("digraph -> yorum"));
        assert!(undirected.contains("strict graph Akis {"));
        assert!(undirected.contains("graph [bgcolor=\"#ffffff\"];"));
        assert!(undirected.contains("label=\"x -> y -- z\""));
        assert!(undirected.contains("a -- b -- c;"));

        let back = convert_graph_kind(&undirected, DotHeaderKind::Digraph);
        assert!(back.contains("digraph Akis {"));
        assert!(back.contains("a -> b -> c;"));
        assert!(back.contains("label=\"x -> y -- z\""));
    }

    #[test]
    fn applies_tree_and_dag_profiles_and_inserts_subgraph() {
        let src = "graph Net {\n  rankdir=\"LR\";\n  root -- left;\n  root -- right;\n}\n";
        let tree = apply_tree_profile(src);
        assert!(tree.contains("digraph Net {"));
        assert!(tree.contains("rankdir=TB;"));
        assert!(tree.contains("root -> left;"));
        assert!(parse_dot(&tree).is_tree_like());

        let cyclic_src = "digraph Loop {\n  a -> b;\n  b -> a;\n}\n";
        let (dag_out, cyc) = apply_dag_profile(cyclic_src);
        assert!(dag_out.starts_with("strict digraph Loop {"));
        assert_eq!(cyc, Some(("b".to_string(), "a".to_string())));

        let sub = insert_subgraph_in_scope(&tree, 2, "Alt Küme");
        assert!(sub.contains("subgraph cluster_1 {"));
        assert!(sub.contains("label=\"Alt Küme\";"));
        assert_eq!(parse_dot(&sub).missing_close_braces, 0);
    }

    #[test]
    fn patches_layout_routing_options_surgically_and_preserves_other_attrs() {
        // 1. Document with `graph [...]` block
        let with_block = "digraph G {\n  graph [bgcolor=\"#ffffff\", fontname=\"Sans\", fontsize=12];\n  splines=line;\n  node [shape=box, fontname=\"Sans\"];\n  a -> b;\n}\n";
        let updated = patch_graph_layout_options(with_block, "ortho", "prism", "hier");
        assert!(updated.contains("splines=ortho"));
        assert!(updated.contains("overlap=prism"));
        assert!(updated.contains("mode=hier"));
        assert!(!updated.contains("splines=line;"));
        assert!(updated.contains("node [shape=box, fontname=\"Sans\"];"));

        // Changing global style afterward must preserve splines/overlap/mode and node shape
        let restyled = patch_graph_style(&updated, "#f6f5f4", "Noto Sans", 13);
        let parsed = parse_dot(&restyled);
        assert_eq!(parsed.graph_style.splines, "ortho");
        assert_eq!(parsed.graph_style.overlap, "prism");
        assert_eq!(parsed.graph_style.layout_mode, "hier");
        assert_eq!(
            parsed.graph_style.node_default_attrs.get("shape").map(String::as_str),
            Some("box")
        );

        // Clearing back to Default removes attributes cleanly
        let cleared = patch_graph_layout_options(&updated, "", "", "");
        let parsed_clear = parse_dot(&cleared);
        assert_eq!(parsed_clear.graph_style.splines, "");
        assert_eq!(parsed_clear.graph_style.overlap, "");
        assert_eq!(parsed_clear.graph_style.layout_mode, "");

        // 2. Document without `graph [...]` (standalone assignments, preserving indent & node/edge defaults)
        let standalone = "digraph Typst {\n    rankdir=\"LR\";\n    node [shape=box];\n    a -> b;\n}\n";
        let patched = patch_graph_layout_options(standalone, "ortho", "prism", "");
        assert!(patched.contains("    splines=ortho;"));
        assert!(patched.contains("    overlap=prism;"));
        assert!(patched.contains("    rankdir=\"LR\";"));
        assert!(patched.contains("    node [shape=box];"));

        let patched2 = patch_graph_layout_options(&patched, "", "voronoi", "ipsep");
        assert!(!patched2.contains("splines="));
        assert!(patched2.contains("    overlap=voronoi;"));
        assert!(patched2.contains("    mode=ipsep;"));
    }
}
