use crate::i18n::t;

#[derive(Debug, Clone, Copy)]
pub struct DotTemplate {
    pub id: &'static str,
    pub title_key: &'static str,
    pub recommended_engine: &'static str,
}

pub const TEMPLATES: &[DotTemplate] = &[
    DotTemplate {
        id: "workflow",
        title_key: "Clustered Workflow",
        recommended_engine: "dot",
    },
    DotTemplate {
        id: "fsm",
        title_key: "State Machine (FSM)",
        recommended_engine: "dot",
    },
    DotTemplate {
        id: "architecture",
        title_key: "GNOME & Rust Architecture",
        recommended_engine: "dot",
    },
    DotTemplate {
        id: "network",
        title_key: "Undirected Network (neato)",
        recommended_engine: "neato",
    },
];

pub fn template_source(id: &str) -> String {
    match id {
        "fsm" => format!(
            r##"// {}
digraph FSM {{
  rankdir=LR;
  graph [bgcolor="#ffffff", fontname="Sans", fontsize=12];
  node [fontname="Sans", fontsize=12];
  edge [fontname="Sans", fontsize=11];

  idle [label="{}", shape=ellipse, style=filled, fillcolor="#f6f5f4", fontcolor="#242424"];
  running [label="{}", shape=box, style="filled,rounded", fillcolor="#dbeafe", fontcolor="#1e3a8a"];
  retry [label="{}", shape=diamond, style=filled, fillcolor="#fef3c7", fontcolor="#78350f"];
  done [label="{}", shape=box, style="filled,rounded", fillcolor="#dcfce7", fontcolor="#14532d"];

  idle -> running [label="{}"];
  running -> done [label="{}"];
  running -> retry [label="{}", style=dashed];
  retry -> running [label="{}"];
}}
"##,
            t("State Machine (FSM)"),
            t("Idle"),
            t("Running"),
            t("Retry?"),
            t("Completed"),
            t("start"),
            t("finish"),
            t("timeout"),
            t("again"),
        ),
        "architecture" => format!(
            r##"// Culhalik — github.com/oerisen/culhalik
digraph CulhalikArchitecture {{
  rankdir=TB;
  graph [bgcolor="#ffffff", fontname="Sans", fontsize=12];
  node [fontname="Sans", fontsize=12];
  edge [fontname="Sans", fontsize=11];

  editor [label="GtkSourceView 5", shape=box, style="filled,rounded", fillcolor="#dbeafe", fontcolor="#1e3a8a"];

  subgraph cluster_core {{
    label="{}";
    style=dashed;
    color="#94a3b8";
    parser [label="DOT Parser & Patcher", shape=diamond, style=filled, fillcolor="#ede9fe", fontcolor="#4c1d95"];
    worker [label="Graphviz (150ms)", shape=cylinder, style=filled, fillcolor="#ffedd5", fontcolor="#7c2d12"];
  }}

  canvas [label="librsvg + Cairo", shape=box, style="filled,rounded", fillcolor="#dcfce7", fontcolor="#14532d"];

  editor -> parser [label="CST"];
  editor -> worker [label="debounce"];
  worker -> canvas [label="SVG"];
  canvas -> parser [label="{}", style=dashed];
}}
"##,
            t("Async Core"),
            t("patch"),
        ),
        "network" => format!(
            r##"// {}
graph MeshNetwork {{
  graph [bgcolor="#ffffff", fontname="Sans", fontsize=12];
  node [fontname="Sans", fontsize=12, shape=circle, style=filled];
  edge [fontname="Sans", fontsize=11];

  core [label="{}", fillcolor="#dbeafe", fontcolor="#1e3a8a"];
  node_a [label="A", fillcolor="#dcfce7", fontcolor="#14532d"];
  node_b [label="B", fillcolor="#dcfce7", fontcolor="#14532d"];
  node_c [label="C", fillcolor="#fef3c7", fontcolor="#78350f"];
  node_d [label="D", fillcolor="#ede9fe", fontcolor="#4c1d95"];

  core -- node_a;
  core -- node_b;
  core -- node_c;
  core -- node_d;
  node_a -- node_b [style=dashed];
  node_c -- node_d [style=dashed];
}}
"##,
            t("Undirected Network (neato)"),
            t("Hub"),
        ),
        _ => format!(
            r##"// Culhalik — Graphviz DOT (github.com/oerisen/culhalik)
digraph Workflow {{
  rankdir=TB;
  graph [bgcolor="#ffffff", fontname="Sans", fontsize=12];
  node [fontname="Sans", fontsize=12];
  edge [fontname="Sans", fontsize=11];

  start [label="{}", shape=ellipse, style=filled, fillcolor="#dcfce7", fontcolor="#14532d"];

  subgraph cluster_verify {{
    label="{}";
    style=dashed;
    color="#94a3b8";
    check [label="{}", shape=diamond, style=filled, fillcolor="#fef3c7", fontcolor="#78350f"];
    db [label="{}", shape=cylinder, style=filled, fillcolor="#dbeafe", fontcolor="#1e3a8a"];
  }}

  finish [label="{}", shape=box, style="filled,rounded", fillcolor="#ede9fe", fontcolor="#4c1d95"];

  start -> check;
  check -> db [label="{}"];
  check -> finish [label="{}", style=dashed];
  db -> finish;
}}
"##,
            t("Start"),
            t("Verification Layer"),
            t("Authorized?"),
            t("Database"),
            t("Done"),
            t("Yes"),
            t("Skip"),
        ),
    }
}
