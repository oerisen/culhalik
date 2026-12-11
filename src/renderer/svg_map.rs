use rsvg::prelude::HandleExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Node,
    Edge,
    Cluster,
}

#[derive(Debug, Clone)]
pub struct SvgRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl SvgRect {
    pub fn contains(&self, px: f64, py: f64, pad: f64) -> bool {
        px >= self.x - pad
            && px <= self.x + self.width + pad
            && py >= self.y - pad
            && py <= self.y + self.height + pad
    }

    pub fn port_center(&self) -> (f64, f64) {
        (self.x + self.width + 2.0, self.y + self.height / 2.0)
    }

    pub fn area(&self) -> f64 {
        self.width * self.height
    }
}

#[derive(Debug, Clone)]
pub struct MappedElement {
    #[allow(dead_code)]
    pub svg_id: String,
    pub kind: ElementKind,
    pub title: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub rect: SvgRect,
}

#[derive(Debug, Clone)]
pub enum HitResult {
    NodePort(String),
    Element(MappedElement),
}

pub struct SvgDocument {
    pub handle: rsvg::Handle,
    pub width: f64,
    pub height: f64,
    pub elements: Vec<MappedElement>,
}

impl SvgDocument {
    pub fn from_svg_bytes(bytes: &[u8]) -> Result<Self, String> {
        let raw_svg = std::str::from_utf8(bytes).map_err(|e| format!("UTF-8 SVG error: {e}"))?;
        let raw_xml = roxmltree::Document::parse_with_options(
            raw_svg,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..roxmltree::ParsingOptions::default()
            },
        )
        .map_err(|e| format!("XML parse error: {e}"))?;

        let normalized_owned = normalize_graphviz_dpi_viewbox(&raw_xml, raw_svg);
        let svg_text = normalized_owned.as_deref().unwrap_or(raw_svg);
        let xml = if normalized_owned.is_some() {
            roxmltree::Document::parse_with_options(
                svg_text,
                roxmltree::ParsingOptions {
                    allow_dtd: true,
                    ..roxmltree::ParsingOptions::default()
                },
            )
            .map_err(|e| format!("XML parse error: {e}"))?
        } else {
            raw_xml
        };

        let handle =
            rsvg::Handle::from_data(svg_text.as_bytes()).map_err(|e| format!("librsvg error: {e}"))?;
        handle.set_dpi(96.0);

        let (width, height) = handle
            .intrinsic_size_in_pixels()
            .filter(|(w, h)| *w > 1.0 && *h > 1.0)
            .or_else(|| parse_viewbox_size(&xml))
            .unwrap_or((480.0, 320.0));

        let viewport = rsvg::Rectangle::new(0.0, 0.0, width, height);
        let mut elements = Vec::new();

        for node in xml.descendants() {
            if !node.is_element() || node.tag_name().name() != "g" {
                continue;
            }
            let Some(svg_id) = node.attribute("id") else {
                continue;
            };
            let class = node.attribute("class").unwrap_or("");
            let kind = match class {
                "node" => ElementKind::Node,
                "edge" => ElementKind::Edge,
                "cluster" => ElementKind::Cluster,
                _ => continue,
            };

            let title = node
                .children()
                .find(|c| c.is_element() && c.tag_name().name() == "title")
                .and_then(|c| c.text())
                .unwrap_or(svg_id)
                .trim()
                .to_string();

            let (from, to) = if kind == ElementKind::Edge {
                split_edge_title(&title)
            } else {
                (None, None)
            };

            let layer_id = format!("#{svg_id}");
            if let Ok((ink, _logical)) = handle.geometry_for_layer(Some(&layer_id), &viewport) {
                elements.push(MappedElement {
                    svg_id: svg_id.to_string(),
                    kind,
                    title,
                    from,
                    to,
                    rect: SvgRect {
                        x: ink.x(),
                        y: ink.y(),
                        width: ink.width().max(6.0),
                        height: ink.height().max(6.0),
                    },
                });
            }
        }

        Ok(Self {
            handle,
            width,
            height,
            elements,
        })
    }

    pub fn hit_test(&self, sx: f64, sy: f64, port_radius: f64) -> Option<HitResult> {
        // 1. Check modeless '+' quick-connect port handles on nodes first
        for el in self.elements.iter().filter(|e| e.kind == ElementKind::Node) {
            let (px, py) = el.rect.port_center();
            let dist = ((sx - px).powi(2) + (sy - py).powi(2)).sqrt();
            if dist <= port_radius {
                return Some(HitResult::NodePort(el.title.clone()));
            }
        }

        // 2. Check nodes (prefer smallest bounding box if overlapping)
        let mut best_node: Option<&MappedElement> = None;
        for el in self.elements.iter().filter(|e| e.kind == ElementKind::Node) {
            if el.rect.contains(sx, sy, 3.0) {
                if best_node.is_none_or(|b| el.rect.area() < b.rect.area()) {
                    best_node = Some(el);
                }
            }
        }
        if let Some(node) = best_node {
            return Some(HitResult::Element(node.clone()));
        }

        // 3. Check edges with generous hit padding (Fitts's Law)
        let mut best_edge: Option<&MappedElement> = None;
        for el in self.elements.iter().filter(|e| e.kind == ElementKind::Edge) {
            if el.rect.contains(sx, sy, 7.0) {
                if best_edge.is_none_or(|b| el.rect.area() < b.rect.area()) {
                    best_edge = Some(el);
                }
            }
        }
        if let Some(edge) = best_edge {
            return Some(HitResult::Element(edge.clone()));
        }

        None
    }

    pub fn find_node(&self, id: &str) -> Option<&MappedElement> {
        self.elements
            .iter()
            .find(|e| e.kind == ElementKind::Node && e.title == id)
    }

    pub fn hovered_node_at(&self, sx: f64, sy: f64, port_radius: f64) -> Option<String> {
        // Keep hover active over both the + port circle and the node shape itself
        for el in self.elements.iter().filter(|e| e.kind == ElementKind::Node) {
            let (px, py) = el.rect.port_center();
            let dist = ((sx - px).powi(2) + (sy - py).powi(2)).sqrt();
            if dist <= port_radius {
                return Some(el.title.clone());
            }
        }
        let mut best: Option<&MappedElement> = None;
        for el in self.elements.iter().filter(|e| e.kind == ElementKind::Node) {
            if el.rect.contains(sx, sy, 4.0)
                && best.is_none_or(|b| el.rect.area() < b.rect.area())
            {
                best = Some(el);
            }
        }
        best.map(|e| e.title.clone())
    }

    pub fn find_cluster(&self, cluster_id: &str) -> Option<&MappedElement> {
        self.elements
            .iter()
            .find(|e| e.kind == ElementKind::Cluster && e.title == cluster_id)
    }
}

fn parse_viewbox_nums(doc: &roxmltree::Document) -> Option<[f64; 4]> {
    let svg = doc.root_element();
    let vb = svg.attribute("viewBox")?;
    let nums: Vec<f64> = vb
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
        Some([nums[0], nums[1], nums[2], nums[3]])
    } else {
        None
    }
}

fn parse_viewbox_size(doc: &roxmltree::Document) -> Option<(f64, f64)> {
    let [_, _, w, h] = parse_viewbox_nums(doc)?;
    Some((w, h))
}

fn parse_pt_length(attr: &str) -> Option<f64> {
    let trimmed = attr.trim();
    let num = trimmed
        .strip_suffix("pt")
        .or_else(|| trimmed.strip_suffix("px"))
        .unwrap_or(trimmed);
    num.trim().parse::<f64>().ok().filter(|v| *v > 0.0)
}

fn parse_graph0_scale(doc: &roxmltree::Document) -> Option<(f64, f64)> {
    let g0 = doc
        .descendants()
        .find(|n| n.is_element() && n.tag_name().name() == "g" && n.attribute("id") == Some("graph0"))?;
    let transform = g0.attribute("transform")?;
    let idx = transform.find("scale(")?;
    let rest = &transform[idx + 6..];
    let end = rest.find(')')?;
    let nums: Vec<f64> = rest[..end]
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    match nums.as_slice() {
        [sx, sy] if *sx > 0.0 && *sy > 0.0 => Some((*sx, *sy)),
        [s] if *s > 0.0 => Some((*s, *s)),
        _ => None,
    }
}

/// Repairs Graphviz's native SVG `dpi` bug where `<svg width/height>` and
/// `<g id="graph0" transform="scale(dpi/72 ...)">` are scaled while `viewBox`
/// stays unscaled, causing librsvg to clip the right and bottom of the graph.
fn normalize_graphviz_dpi_viewbox(doc: &roxmltree::Document, raw_svg: &str) -> Option<String> {
    let svg = doc.root_element();
    let [vx, vy, vbw, vbh] = parse_viewbox_nums(doc)?;
    let w_attr = svg.attribute("width").and_then(parse_pt_length)?;
    let h_attr = svg.attribute("height").and_then(parse_pt_length)?;
    let (sx, sy) = parse_graph0_scale(doc)?;

    if (sx - 1.0).abs() < 0.02 && (sy - 1.0).abs() < 0.02 {
        return None;
    }

    let expected_w = vbw * sx;
    let expected_h = vbh * sy;
    let w_matches = (expected_w - w_attr).abs() <= w_attr * 0.08 + 2.0;
    let h_matches = (expected_h - h_attr).abs() <= h_attr * 0.08 + 2.0;
    if !w_matches || !h_matches {
        return None;
    }

    let old_vb = svg.attribute("viewBox")?;
    let needle_dq = format!("viewBox=\"{old_vb}\"");
    let needle_sq = format!("viewBox='{old_vb}'");
    let replacement = format!(
        "viewBox=\"{:.2} {:.2} {:.2} {:.2}\"",
        vx * sx,
        vy * sy,
        expected_w,
        expected_h
    );
    if raw_svg.contains(&needle_dq) {
        Some(raw_svg.replacen(&needle_dq, &replacement, 1))
    } else if raw_svg.contains(&needle_sq) {
        Some(raw_svg.replacen(&needle_sq, &replacement, 1))
    } else {
        None
    }
}

fn split_edge_title(title: &str) -> (Option<String>, Option<String>) {
    if let Some((a, b)) = title.split_once("->") {
        (Some(a.trim().to_string()), Some(b.trim().to_string()))
    } else if let Some((a, b)) = title.split_once("--") {
        (Some(a.trim().to_string()), Some(b.trim().to_string()))
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::graphviz::render_dot;
    use std::io::Write;
    use std::process::{Command, Stdio};

    #[test]
    fn parses_real_graphviz_svg_with_doctype_dtd() {
        let rendered = render_dot(
            "digraph T { subgraph cluster_a { label=\"C\"; a [label=\"A\"]; b [label=\"B\"]; } a -> b; }",
            "dot",
            "svg",
        )
        .expect("Graphviz should produce SVG with DOCTYPE");
        let svg_str = std::str::from_utf8(&rendered.bytes).unwrap();
        assert!(svg_str.contains("<!DOCTYPE svg"), "Expected Graphviz SVG DOCTYPE");

        let xml = roxmltree::Document::parse_with_options(
            svg_str,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..roxmltree::ParsingOptions::default()
            },
        )
        .expect("roxmltree should parse Graphviz SVG with DTD");
        assert_eq!(xml.root_element().tag_name().name(), "svg");
    }

    #[test]
    fn renders_dpi_300_dot_without_clipping_nodes() {
        let dot = "digraph Dpi { dpi=300; rankdir=LR; a [label=\"START\"]; b [label=\"MIDDLE\"]; c [label=\"END\"]; a -> b -> c; }";
        let rendered = render_dot(dot, "dot", "svg").expect("render dpi=300 DOT");
        let doc = SvgDocument::from_svg_bytes(&rendered.bytes).expect("parse dpi=300 SVG");

        let c_node = doc.find_node("c").expect("node c must be mapped");
        assert!(
            c_node.rect.x + c_node.rect.width <= doc.width + 4.0,
            "Rightmost node c ({:.1}..{:.1}) must stay inside SVG width {:.1}",
            c_node.rect.x,
            c_node.rect.x + c_node.rect.width,
            doc.width
        );
    }

    #[test]
    fn normalizes_raw_unscaled_viewbox_from_dot_dpi_300() {
        // Invoke raw `dot -Tsvg` WITHOUT -Gdpi=72 to verify Layer 2 viewBox repair
        let dot = "digraph DpiRaw { dpi=300; rankdir=LR; a -> b -> c; }";
        let mut child = Command::new("dot")
            .arg("-Tsvg")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn raw dot");
        child.stdin.take().unwrap().write_all(dot.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());

        let doc = SvgDocument::from_svg_bytes(&out.stdout).expect("normalize raw dpi=300 SVG");
        let c_node = doc.find_node("c").expect("node c must be mapped");
        assert!(
            c_node.rect.x + c_node.rect.width <= doc.width + 8.0,
            "Normalized raw dpi=300 node c ({:.1}..{:.1}) must stay inside SVG width {:.1}",
            c_node.rect.x,
            c_node.rect.x + c_node.rect.width,
            doc.width
        );
    }

    #[test]
    fn renders_typst_dongusu_dpi150_all_five_nodes_unclipped() {
        let dot = r##"digraph TypstDongusu {
    rankdir="LR";
    dpi=150;
    bgcolor="white";
    pad="0.25";
    nodesep="0.45";
    ranksep="0.55";
    fontname="DejaVu Sans";
    node [shape=box, style="rounded,filled", fontname="DejaVu Sans", fontsize=10.5, margin="0.16,0.1", color="#CBD5E1"];
    edge [fontname="DejaVu Sans", fontsize=9, color="#475569"];

    ISC_MD [label="Metin / Rapor İşçisi\n(Usta Yapısına Göre)", fillcolor="#F3E8FF", color="#9333EA"];
    TY_ISC [label="Typst Dizgi İşçisi", fillcolor="#DBEAFE", color="#2563EB"];
    COMP [shape=diamond, label="Gömülü typst-as-lib\nDerleyicisi", fillcolor="#FEF3C7", color="#D97706"];
    VIEW [label="gdk::MemoryTexture\nCanlı Görünüm / PDF", fillcolor="#D1FAE5", color="#059669"];
    FIX [label="Hata Geri Beslemesi:\nMarkdown + Hatalı Typst\n+ Satır/Sütun Mesajı", fillcolor="#FEE2E2", color="#DC2626"];

    ISC_MD -> TY_ISC [label="Zengin Markdown"];
    TY_ISC -> COMP [label="Semantik Typst"];
    COMP -> VIEW [color="#059669", label="Derleme Başarılı"];
    COMP -> FIX [color="#DC2626", label="Derleme Hatası"];
    FIX -> TY_ISC [color="#DC2626", label="Onar ve tekrar derle"];
}"##;

        // 1. Standard Culhalik path (with -Gdpi=72)
        let rendered = render_dot(dot, "dot", "svg").expect("render TypstDongusu");
        let doc1 = SvgDocument::from_svg_bytes(&rendered.bytes).expect("parse TypstDongusu");
        for id in ["ISC_MD", "TY_ISC", "COMP", "VIEW", "FIX"] {
            let n = doc1.find_node(id).unwrap_or_else(|| panic!("missing node {id}"));
            assert!(
                n.rect.x >= -2.0
                    && n.rect.y >= -2.0
                    && n.rect.x + n.rect.width <= doc1.width + 4.0
                    && n.rect.y + n.rect.height <= doc1.height + 4.0,
                "Node {id} rect {:?} out of bounds {}x{}",
                n.rect,
                doc1.width,
                doc1.height
            );
        }

        // 2. Raw `dot -Tsvg` path (without -Gdpi=72) -> Layer 2 viewBox repair
        let mut child = Command::new("dot")
            .arg("-Tsvg")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("spawn raw dot");
        child.stdin.take().unwrap().write_all(dot.as_bytes()).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());

        let doc2 = SvgDocument::from_svg_bytes(&out.stdout).expect("parse raw TypstDongusu");
        for id in ["ISC_MD", "TY_ISC", "COMP", "VIEW", "FIX"] {
            let n = doc2.find_node(id).unwrap_or_else(|| panic!("missing raw node {id}"));
            assert!(
                n.rect.x >= -2.0
                    && n.rect.y >= -2.0
                    && n.rect.x + n.rect.width <= doc2.width + 8.0
                    && n.rect.y + n.rect.height <= doc2.height + 8.0,
                "Raw node {id} rect {:?} out of bounds {}x{}",
                n.rect,
                doc2.width,
                doc2.height
            );
        }
    }
}
