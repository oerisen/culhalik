use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotHeaderKind {
    Digraph,
    Graph,
    StrictDigraph,
    StrictGraph,
}

impl DotHeaderKind {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Digraph => "digraph",
            Self::Graph => "graph",
            Self::StrictDigraph => "strict digraph",
            Self::StrictGraph => "strict graph",
        }
    }

    pub fn is_undirected(self) -> bool {
        matches!(self, Self::Graph | Self::StrictGraph)
    }

    pub fn edge_op(self) -> &'static str {
        if self.is_undirected() { "--" } else { "->" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphTypeChoice {
    Digraph,
    Graph,
    StrictDigraph,
    StrictGraph,
    Tree,
    Dag,
}

impl GraphTypeChoice {
    pub fn from_action_id(id: &str) -> Option<Self> {
        match id {
            "digraph" => Some(Self::Digraph),
            "graph" => Some(Self::Graph),
            "strict-digraph" => Some(Self::StrictDigraph),
            "strict-graph" => Some(Self::StrictGraph),
            "tree" => Some(Self::Tree),
            "dag" => Some(Self::Dag),
            _ => None,
        }
    }

    pub fn from_dropdown_index(idx: u32) -> Option<Self> {
        match idx {
            0 => Some(Self::Digraph),
            1 => Some(Self::Graph),
            2 => Some(Self::StrictDigraph),
            3 => Some(Self::StrictGraph),
            4 => Some(Self::Tree),
            5 => Some(Self::Dag),
            _ => None,
        }
    }

    pub fn dropdown_index_for_header(kind: DotHeaderKind) -> u32 {
        match kind {
            DotHeaderKind::Digraph => 0,
            DotHeaderKind::Graph => 1,
            DotHeaderKind::StrictDigraph => 2,
            DotHeaderKind::StrictGraph => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockSpan {
    pub title: String,
    pub start_line: usize,
    pub end_line: usize,
    pub cluster_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DotNode {
    pub id: String,
    pub label: String,
    pub shape: String,
    pub style: String,
    pub fillcolor: String,
    pub fontcolor: String,
    pub line: usize,
    pub attrs: BTreeMap<String, String>,
    pub cluster: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DotEdge {
    pub from: String,
    pub to: String,
    pub op: String,
    pub label: String,
    pub style: String,
    pub line: usize,
    pub attrs: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphStyle {
    pub bgcolor: String,
    pub fontname: String,
    pub fontsize: u32,
    pub splines: String,
    pub overlap: String,
    pub layout_mode: String,
    pub graph_line: Option<usize>,
    pub node_default_line: Option<usize>,
    pub edge_default_line: Option<usize>,
    pub graph_attrs: BTreeMap<String, String>,
    pub node_default_attrs: BTreeMap<String, String>,
    pub edge_default_attrs: BTreeMap<String, String>,
}

impl Default for GraphStyle {
    fn default() -> Self {
        Self {
            bgcolor: "transparent".to_string(),
            fontname: "Sans".to_string(),
            fontsize: 12,
            splines: String::new(),
            overlap: String::new(),
            layout_mode: String::new(),
            graph_line: None,
            node_default_line: None,
            edge_default_line: None,
            graph_attrs: BTreeMap::new(),
            node_default_attrs: BTreeMap::new(),
            edge_default_attrs: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedDot {
    pub is_undirected: bool,
    pub header_kind: DotHeaderKind,
    #[allow(dead_code)]
    pub header_line: Option<usize>,
    pub blocks: Vec<BlockSpan>,
    pub unclosed_lines: Vec<usize>,
    pub missing_close_braces: usize,
    pub graph_style: GraphStyle,
    pub nodes: Vec<DotNode>,
    pub edges: Vec<DotEdge>,
}

impl ParsedDot {
    /// Returns matching block spans containing `line_no` (1-indexed), ordered innermost-first.
    pub fn active_scopes_for_line(&self, line_no: usize) -> Vec<&BlockSpan> {
        let mut scopes: Vec<&BlockSpan> = self
            .blocks
            .iter()
            .filter(|b| line_no >= b.start_line && line_no <= b.end_line)
            .collect();
        scopes.sort_by_key(|b| b.end_line.saturating_sub(b.start_line));
        scopes
    }

    pub fn scope_breadcrumb(&self, line_no: usize) -> String {
        let scopes = self.active_scopes_for_line(line_no);
        if scopes.is_empty() {
            "global".to_string()
        } else {
            scopes
                .into_iter()
                .rev()
                .map(|b| b.title.as_str())
                .collect::<Vec<_>>()
                .join(" ▸ ")
        }
    }

    pub fn active_cluster_for_line(&self, line_no: usize) -> Option<String> {
        self.active_scopes_for_line(line_no)
            .into_iter()
            .find_map(|b| b.cluster_id.clone())
    }

    pub fn find_node(&self, id: &str) -> Option<&DotNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_edge(&self, from: &str, to: &str) -> Option<&DotEdge> {
        self.edges
            .iter()
            .find(|e| (e.from == from && e.to == to) || (self.is_undirected && e.from == to && e.to == from))
    }

    /// Detects a directed cycle using 3-color DFS and returns a back-edge `(from, to)` if found.
    pub fn detect_directed_cycle(&self) -> Option<(String, String)> {
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut all_nodes: BTreeSet<&str> = BTreeSet::new();
        for n in &self.nodes {
            all_nodes.insert(n.id.as_str());
        }
        for e in &self.edges {
            if e.from == e.to {
                return Some((e.from.clone(), e.to.clone()));
            }
            all_nodes.insert(e.from.as_str());
            all_nodes.insert(e.to.as_str());
            adj.entry(e.from.as_str()).or_default().push(e.to.as_str());
        }

        // 0 = unvisited, 1 = visiting, 2 = done
        let mut color: BTreeMap<&str, u8> = BTreeMap::new();
        fn dfs<'a>(
            u: &'a str,
            adj: &BTreeMap<&'a str, Vec<&'a str>>,
            color: &mut BTreeMap<&'a str, u8>,
        ) -> Option<(String, String)> {
            color.insert(u, 1);
            if let Some(neighbors) = adj.get(u) {
                for &v in neighbors {
                    match color.get(v).copied().unwrap_or(0) {
                        1 => return Some((u.to_string(), v.to_string())),
                        0 => {
                            if let Some(cyc) = dfs(v, adj, color) {
                                return Some(cyc);
                            }
                        }
                        _ => {}
                    }
                }
            }
            color.insert(u, 2);
            None
        }

        for node in all_nodes {
            if color.get(node).copied().unwrap_or(0) == 0
                && let Some(cyc) = dfs(node, &adj, &mut color)
            {
                return Some(cyc);
            }
        }
        None
    }

    /// Returns the first node that has more than one incoming edge (non-tree merge node).
    pub fn multi_parent_node(&self) -> Option<String> {
        let mut in_deg: BTreeMap<&str, usize> = BTreeMap::new();
        for e in &self.edges {
            let entry = in_deg.entry(e.to.as_str()).or_insert(0);
            *entry += 1;
            if *entry > 1 {
                return Some(e.to.clone());
            }
        }
        None
    }

    /// Returns true if the graph is directed, acyclic, and every node has at most one parent.
    #[allow(dead_code)]
    pub fn is_tree_like(&self) -> bool {
        !self.is_undirected
            && self.detect_directed_cycle().is_none()
            && self.multi_parent_node().is_none()
    }
}

static RE_ATTR: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(?:"((?:\\.|[^"\\])*)"|([A-Za-z0-9_#.-]+))"#)
        .expect("valid attr regex")
});

static RE_TOP_HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)^(strict\s+)?(digraph|graph)\b(?:\s*(?:\{|"[^"]+"|[A-Za-z0-9_\p{L}]+)|\s*$)"#)
        .expect("valid top header regex")
});

static RE_BLOCK_HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?i)\b(strict\s+)?(digraph|graph|subgraph)\s*(?:"([^"]+)"|([A-Za-z0-9_\p{L}]+))?"#)
        .expect("valid block header regex")
});

static RE_EDGE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"^(?:"([^"]+)"|([A-Za-z0-9_\p{L}]+))\s*(->|--)\s*(?:"([^"]+)"|([A-Za-z0-9_\p{L}]+))\s*(?:\[(.*)\])?\s*;?$"#)
        .expect("valid edge regex")
});

static RE_NODE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"^(?:"([^"]+)"|([A-Za-z0-9_\p{L}]+))\s*(?:\[(.*)\])?\s*;?$"#)
        .expect("valid node regex")
});

static RE_GRAPH_DEFAULT: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"^(graph|node|edge)\s*\[(.*)\]\s*;?$"#).expect("valid default regex"));

pub fn parse_attrs(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for cap in RE_ATTR.captures_iter(raw) {
        let key = cap[1].to_string();
        let val = cap
            .get(2)
            .map(|m| m.as_str().replace("\\\"", "\""))
            .or_else(|| cap.get(3).map(|m| m.as_str().to_string()))
            .unwrap_or_default();
        map.insert(key, val);
    }
    map
}

pub fn format_attrs(attrs: &BTreeMap<String, String>) -> String {
    if attrs.is_empty() {
        return String::new();
    }
    let parts: Vec<String> = attrs
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| {
            let needs_quotes = !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if needs_quotes {
                format!("{k}=\"{}\"", v.replace('"', "\\\""))
            } else {
                format!("{k}={v}")
            }
        })
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" [{}]", parts.join(", "))
    }
}

pub fn parse_dot(src: &str) -> ParsedDot {
    let mut is_undirected = false;
    let mut header_kind = DotHeaderKind::Digraph;
    let mut header_line: Option<usize> = None;
    let mut blocks: Vec<BlockSpan> = Vec::new();
    let mut stack: Vec<(String, usize, Option<String>)> = Vec::new();
    let mut graph_style = GraphStyle::default();
    let mut nodes_map: BTreeMap<String, DotNode> = BTreeMap::new();
    let mut node_order: Vec<String> = Vec::new();
    let mut edges: Vec<DotEdge> = Vec::new();
    let mut saw_graph_kind = false;
    let mut in_block_comment = false;

    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let uncommented = strip_comments_line(raw_line, &mut in_block_comment);
        let clean = uncommented.trim();

        if !saw_graph_kind
            && let Some(cap) = RE_TOP_HEADER.captures(clean)
        {
            let is_strict = cap.get(1).is_some();
            let kw = cap[2].to_ascii_lowercase();
            header_kind = match (is_strict, kw.as_str()) {
                (false, "digraph") => DotHeaderKind::Digraph,
                (false, "graph") => DotHeaderKind::Graph,
                (true, "digraph") => DotHeaderKind::StrictDigraph,
                (true, "graph") => DotHeaderKind::StrictGraph,
                _ => DotHeaderKind::Digraph,
            };
            is_undirected = header_kind.is_undirected();
            header_line = Some(line_no);
            saw_graph_kind = true;
        }

        // Track block spans using quote-aware brace scanning
        let header_info = RE_BLOCK_HEADER.captures(clean).map(|cap| {
            let kind = cap[2].to_ascii_lowercase();
            let name = cap
                .get(3)
                .or_else(|| cap.get(4))
                .map(|m| m.as_str().to_string());
            let title = match &name {
                Some(n) => format!("{kind} {n}"),
                None => kind,
            };
            let cluster_id = name.filter(|n| n.starts_with("cluster"));
            (title, cluster_id)
        });

        let mut in_quotes = false;
        let mut prev_bs = false;
        let mut line_had_brace = false;
        for ch in clean.chars() {
            if ch == '"' && !prev_bs {
                in_quotes = !in_quotes;
            }
            prev_bs = ch == '\\' && !prev_bs;
            if in_quotes {
                continue;
            }
            if ch == '{' {
                line_had_brace = true;
                let (title, cluster_id) = header_info
                    .clone()
                    .unwrap_or_else(|| ("block".to_string(), None));
                stack.push((title, line_no, cluster_id));
            } else if ch == '}' {
                line_had_brace = true;
                if let Some((title, start_line, cluster_id)) = stack.pop() {
                    blocks.push(BlockSpan {
                        title,
                        start_line,
                        end_line: line_no,
                        cluster_id,
                    });
                }
            }
        }

        if clean.is_empty() || line_had_brace {
            continue;
        }

        let current_cluster = stack.iter().rev().find_map(|(_, _, c)| c.clone());

        // Global graph/node/edge defaults
        if let Some(cap) = RE_GRAPH_DEFAULT.captures(clean) {
            let kind = &cap[1];
            let attrs = parse_attrs(&cap[2]);
            match kind {
                "graph" if stack.len() <= 1 && current_cluster.is_none() => {
                    graph_style.graph_line = Some(line_no);
                    graph_style.graph_attrs = attrs.clone();
                    if let Some(bg) = attrs.get("bgcolor") {
                        graph_style.bgcolor = bg.clone();
                    }
                    if let Some(fnm) = attrs.get("fontname") {
                        graph_style.fontname = fnm.clone();
                    }
                    if let Some(fs) = attrs.get("fontsize").and_then(|s| s.parse::<u32>().ok()) {
                        graph_style.fontsize = fs;
                    }
                    if let Some(sp) = attrs.get("splines") {
                        graph_style.splines = sp.clone();
                    }
                    if let Some(ov) = attrs.get("overlap") {
                        graph_style.overlap = ov.clone();
                    }
                    if let Some(md) = attrs.get("mode") {
                        graph_style.layout_mode = md.clone();
                    }
                }
                "node" if stack.len() <= 1 && current_cluster.is_none() => {
                    graph_style.node_default_line = Some(line_no);
                    graph_style.node_default_attrs = attrs.clone();
                    if let Some(fnm) = attrs.get("fontname") {
                        graph_style.fontname = fnm.clone();
                    }
                    if let Some(fs) = attrs.get("fontsize").and_then(|s| s.parse::<u32>().ok()) {
                        graph_style.fontsize = fs;
                    }
                }
                "edge" if stack.len() <= 1 && current_cluster.is_none() => {
                    graph_style.edge_default_line = Some(line_no);
                    graph_style.edge_default_attrs = attrs.clone();
                }
                _ => {}
            }
            continue;
        }

        // Standalone graph-level assignments (e.g. bgcolor="#ffffff"; splines=ortho; overlap=prism;)
        if clean.contains('=') && !clean.contains('[') && !clean.contains("->") && !clean.contains("--") {
            let attrs = parse_attrs(clean);
            if stack.len() <= 1 && current_cluster.is_none() {
                if let Some(bg) = attrs.get("bgcolor") {
                    graph_style.bgcolor = bg.clone();
                }
                if let Some(fnm) = attrs.get("fontname") {
                    graph_style.fontname = fnm.clone();
                }
                if let Some(fs) = attrs.get("fontsize").and_then(|s| s.parse::<u32>().ok()) {
                    graph_style.fontsize = fs;
                }
                if let Some(sp) = attrs.get("splines") {
                    graph_style.splines = sp.clone();
                }
                if let Some(ov) = attrs.get("overlap") {
                    graph_style.overlap = ov.clone();
                }
                if let Some(md) = attrs.get("mode") {
                    graph_style.layout_mode = md.clone();
                }
            }
            continue;
        }

        // Edge statement
        if let Some(cap) = RE_EDGE.captures(clean) {
            let from = cap
                .get(1)
                .or_else(|| cap.get(2))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            let op = cap[3].to_string();
            let to = cap
                .get(4)
                .or_else(|| cap.get(5))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            let attrs = cap.get(6).map(|m| parse_attrs(m.as_str())).unwrap_or_default();

            for endpoint in [&from, &to] {
                if !nodes_map.contains_key(endpoint) {
                    node_order.push(endpoint.clone());
                    nodes_map.insert(
                        endpoint.clone(),
                        DotNode {
                            id: endpoint.clone(),
                            label: endpoint.clone(),
                            shape: "ellipse".to_string(),
                            style: "solid".to_string(),
                            fillcolor: String::new(),
                            fontcolor: String::new(),
                            line: line_no,
                            attrs: BTreeMap::new(),
                            cluster: current_cluster.clone(),
                        },
                    );
                }
            }

            edges.push(DotEdge {
                from,
                to,
                op,
                label: attrs.get("label").cloned().unwrap_or_default(),
                style: attrs
                    .get("style")
                    .cloned()
                    .unwrap_or_else(|| "solid".to_string()),
                line: line_no,
                attrs,
            });
            continue;
        }

        // Node statement
        if let Some(cap) = RE_NODE.captures(clean) {
            let id = cap
                .get(1)
                .or_else(|| cap.get(2))
                .map(|m| m.as_str().to_string())
                .unwrap_or_default();
            if matches!(id.as_str(), "graph" | "node" | "edge" | "digraph" | "subgraph" | "strict") {
                continue;
            }
            let attrs = cap.get(3).map(|m| parse_attrs(m.as_str())).unwrap_or_default();
            if !nodes_map.contains_key(&id) {
                node_order.push(id.clone());
            }
            let node = DotNode {
                id: id.clone(),
                label: attrs.get("label").cloned().unwrap_or_else(|| id.clone()),
                shape: attrs
                    .get("shape")
                    .cloned()
                    .unwrap_or_else(|| "box".to_string()),
                style: attrs
                    .get("style")
                    .cloned()
                    .unwrap_or_else(|| "solid".to_string()),
                fillcolor: attrs.get("fillcolor").cloned().unwrap_or_default(),
                fontcolor: attrs.get("fontcolor").cloned().unwrap_or_default(),
                line: line_no,
                attrs,
                cluster: current_cluster,
            };
            nodes_map.insert(id, node);
        }
    }

    let missing_close_braces = stack.len();
    let unclosed_lines = stack.into_iter().map(|(_, line, _)| line).collect();
    let nodes = node_order
        .into_iter()
        .filter_map(|id| nodes_map.remove(&id))
        .collect();

    ParsedDot {
        is_undirected,
        header_kind,
        header_line,
        blocks,
        unclosed_lines,
        missing_close_braces,
        graph_style,
        nodes,
        edges,
    }
}

fn strip_comments_line(line: &str, in_block_comment: &mut bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut in_quotes = false;
    let mut prev_bs = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if *in_block_comment {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                *in_block_comment = false;
            }
            continue;
        }
        if c == '"' && !prev_bs {
            in_quotes = !in_quotes;
            prev_bs = false;
            out.push(c);
            continue;
        }
        prev_bs = in_quotes && c == '\\' && !prev_bs;
        if !in_quotes && c == '/' {
            if chars.peek() == Some(&'/') {
                break;
            } else if chars.peek() == Some(&'*') {
                chars.next();
                *in_block_comment = true;
                continue;
            }
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clusters_nodes_edges_and_scopes() {
        let src = r##"digraph Akis {
  graph [bgcolor="#ffffff", fontname="Sans", fontsize=12];
  basla [label="Başlangıç", shape=ellipse];
  subgraph cluster_onay {
    label="Onay Katmanı";
    kontrol [label="Yetki?", shape=diamond];
  }
  basla -> kontrol [label="devam"];
}"##;
        let parsed = parse_dot(src);
        assert!(!parsed.is_undirected);
        assert_eq!(parsed.header_kind, DotHeaderKind::Digraph);
        assert_eq!(parsed.header_line, Some(1));
        assert_eq!(parsed.missing_close_braces, 0);
        assert_eq!(parsed.nodes.len(), 2);
        assert_eq!(parsed.edges.len(), 1);
        assert_eq!(parsed.scope_breadcrumb(6), "digraph Akis ▸ subgraph cluster_onay");
        assert_eq!(
            parsed.active_cluster_for_line(6).as_deref(),
            Some("cluster_onay")
        );
        assert_eq!(parsed.graph_style.bgcolor, "#ffffff");
    }

    #[test]
    fn detects_unclosed_braces() {
        let src = "digraph Broken {\n  a -> b;\n";
        let parsed = parse_dot(src);
        assert_eq!(parsed.missing_close_braces, 1);
        assert_eq!(parsed.unclosed_lines, vec![1]);
    }

    #[test]
    fn detects_all_four_top_level_header_kinds() {
        assert_eq!(
            parse_dot("/* comment */\nstrict digraph G { a -> b; }").header_kind,
            DotHeaderKind::StrictDigraph
        );
        let sg = parse_dot("// comment\nstrict graph U {\n  a -- b;\n}");
        assert_eq!(sg.header_kind, DotHeaderKind::StrictGraph);
        assert!(sg.is_undirected);
        assert_eq!(sg.header_line, Some(2));
        let ug = parse_dot("graph { a -- b; }");
        assert_eq!(ug.header_kind, DotHeaderKind::Graph);
        assert!(ug.is_undirected);
    }

    #[test]
    fn detects_cycles_and_tree_structure() {
        let tree = parse_dot("digraph T {\n  root -> left;\n  root -> right;\n  left -> leaf;\n}\n");
        assert!(tree.detect_directed_cycle().is_none());
        assert!(tree.multi_parent_node().is_none());
        assert!(tree.is_tree_like());

        let dag = parse_dot("strict digraph D {\n  a -> b;\n  a -> c;\n  b -> d;\n  c -> d;\n}\n");
        assert!(dag.detect_directed_cycle().is_none());
        assert_eq!(dag.multi_parent_node().as_deref(), Some("d"));
        assert!(!dag.is_tree_like());

        let cyclic = parse_dot("digraph C {\n  a -> b;\n  b -> c;\n  c -> a;\n}\n");
        assert_eq!(
            cyclic.detect_directed_cycle(),
            Some(("c".to_string(), "a".to_string()))
        );
        assert!(!cyclic.is_tree_like());
    }

    #[test]
    fn parses_graph_layout_routing_attributes() {
        let block_src = "digraph G {\n  graph [bgcolor=\"#ffffff\", splines=ortho, overlap=prism, mode=hier];\n  a -> b;\n}\n";
        let parsed = parse_dot(block_src);
        assert_eq!(parsed.graph_style.splines, "ortho");
        assert_eq!(parsed.graph_style.overlap, "prism");
        assert_eq!(parsed.graph_style.layout_mode, "hier");

        let standalone_src = "graph Net {\n  splines=\"polyline\";\n  overlap=voronoi;\n  mode=ipsep;\n  subgraph cluster_1 {\n    overlap=false;\n    a -- b;\n  }\n}\n";
        let parsed2 = parse_dot(standalone_src);
        assert_eq!(parsed2.graph_style.splines, "polyline");
        assert_eq!(parsed2.graph_style.overlap, "voronoi");
        assert_eq!(parsed2.graph_style.layout_mode, "ipsep");
    }
}
