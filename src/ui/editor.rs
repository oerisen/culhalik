use crate::dot::parser::{ParsedDot, parse_dot};
use crate::dot::patcher;
use crate::i18n::{t, tf};
use adw::prelude::*;
use gtk4::{gio, glib};
use sourceview5::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Clone)]
pub struct DotEditor {
    pub root: gtk4::Box,
    pub view: sourceview5::View,
    pub buffer: sourceview5::Buffer,
    graph_type_btn: gtk4::MenuButton,
    scope_label: gtk4::Label,
    line_label: gtk4::Label,
    symbol_revealer: gtk4::Revealer,
    edge_sym_btn: gtk4::Button,
    block_renderer: sourceview5::GutterRendererText,
    font_provider: gtk4::CssProvider,
    parsed: Rc<RefCell<ParsedDot>>,
    cursor_line: Rc<Cell<usize>>,
    error_line: Rc<Cell<Option<usize>>>,
}

impl DotEditor {
    pub fn new(initial_font_size: u32, show_symbol_bar: bool) -> Self {
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .hexpand(true)
            .vexpand(true)
            .build();
        // Code editors always read left-to-right even in RTL UI locales
        root.set_direction(gtk4::TextDirection::Ltr);

        // 1. Sticky Scope Breadcrumb Bar (with Graph Type Switcher)
        let scope_bar = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .css_classes(["nokta-scope-bar"])
            .build();
        let graph_type_btn = gtk4::MenuButton::builder()
            .label("digraph")
            .tooltip_text(t("Graph Type"))
            .css_classes(["flat", "nokta-type-btn"])
            .build();
        let scope_label = gtk4::Label::builder()
            .label("global")
            .xalign(0.0)
            .hexpand(true)
            .ellipsize(gtk4::pango::EllipsizeMode::Middle)
            .build();
        let line_label = gtk4::Label::builder()
            .label(tf("Line {line}", &[("line", "1")]))
            .css_classes(["dim-label"])
            .build();
        scope_bar.append(&graph_type_btn);
        scope_bar.append(&scope_label);
        scope_bar.append(&line_label);
        root.append(&scope_bar);

        // 2. GtkSourceView 5 Buffer with DOT syntax highlighting & Adwaita theme sync
        let lang_mgr = sourceview5::LanguageManager::default();
        let buffer = match lang_mgr.language("dot") {
            Some(lang) => sourceview5::Buffer::with_language(&lang),
            None => sourceview5::Buffer::new(None),
        };
        buffer.set_highlight_matching_brackets(true);
        apply_adwaita_scheme(&buffer);

        let style_mgr = adw::StyleManager::default();
        {
            let buf_weak = buffer.downgrade();
            style_mgr.connect_dark_notify(move |_| {
                if let Some(buf) = buf_weak.upgrade() {
                    apply_adwaita_scheme(&buf);
                }
            });
        }

        let view = sourceview5::View::with_buffer(&buffer);
        view.set_monospace(true);
        view.set_show_line_numbers(true);
        view.set_highlight_current_line(true);
        view.set_auto_indent(true);
        view.set_indent_on_tab(true);
        view.set_insert_spaces_instead_of_tabs(true);
        view.set_tab_width(2);
        view.set_indent_width(2);
        view.set_left_margin(6);
        view.set_right_margin(10);
        view.set_top_margin(8);
        view.set_bottom_margin(12);
        view.set_direction(gtk4::TextDirection::Ltr);

        view.add_css_class("nokta-editor-view");
        let font_provider = gtk4::CssProvider::new();
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &font_provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        }

        let parsed = Rc::new(RefCell::new(parse_dot("")));
        let cursor_line = Rc::new(Cell::new(1usize));
        let error_line = Rc::new(Cell::new(None::<usize>));

        // 3. Native GtkSourceGutter Block Start/End Guide Renderer (┌ │ └ !)
        let block_renderer = sourceview5::GutterRendererText::builder()
            .xpad(4)
            .xalign(0.5)
            .build();

        {
            let parsed_ref = parsed.clone();
            let cursor_ref = cursor_line.clone();
            let err_ref = error_line.clone();
            let buf_weak = buffer.downgrade();
            block_renderer.connect_query_data(move |renderer, _lines, line_idx| {
                let line_no = (line_idx as usize) + 1;
                let p = parsed_ref.borrow();
                let cur = cursor_ref.get();
                let err_ln = err_ref.get();

                if err_ln == Some(line_no) || p.unclosed_lines.contains(&line_no) {
                    renderer.set_markup("<span foreground='#e01b24' weight='bold'>!</span>");
                    return;
                }

                let scopes = p.active_scopes_for_line(cur);
                if let Some(inner) = scopes.first() {
                    if line_no == inner.start_line {
                        renderer.set_markup("<span foreground='#3584e4' weight='bold'>┌</span>");
                        return;
                    } else if line_no == inner.end_line {
                        renderer.set_markup("<span foreground='#3584e4' weight='bold'>└</span>");
                        return;
                    } else if line_no > inner.start_line && line_no < inner.end_line {
                        renderer.set_markup("<span foreground='#3584e4'>│</span>");
                        return;
                    }
                }

                if let Some(buf) = buf_weak.upgrade() {
                    let start_it = buf.iter_at_line(line_idx as i32).unwrap_or_else(|| buf.start_iter());
                    let mut end_it = start_it;
                    end_it.forward_to_line_end();
                    let line_txt = buf.text(&start_it, &end_it, false);
                    if line_txt.contains('{') {
                        renderer.set_markup("<span alpha='45%'>┌</span>");
                        return;
                    } else if line_txt.contains('}') {
                        renderer.set_markup("<span alpha='45%'>└</span>");
                        return;
                    }
                }

                renderer.set_text(" ");
            });
        }

        let gutter = sourceview5::prelude::ViewExt::gutter(&view, gtk4::TextWindowType::Left);
        gutter.insert(&block_renderer, 10);

        let scrolled = gtk4::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .child(&view)
            .build();
        root.append(&scrolled);

        // 4. HIG Toggleable Ergonomic Bottom Symbol Bar (GtkRevealer)
        let symbol_revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideUp)
            .reveal_child(show_symbol_bar)
            .build();

        let sym_scroll = gtk4::ScrolledWindow::builder()
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .build();
        let sym_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(5)
            .css_classes(["nokta-symbol-bar"])
            .build();

        let edge_sym_btn = gtk4::Button::builder()
            .label("->")
            .css_classes(["nokta-symbol-btn"])
            .tooltip_text("-> / --")
            .build();
        let attr_btn = gtk4::Button::builder()
            .label("[label=\"…\"]")
            .css_classes(["nokta-symbol-btn"])
            .build();
        let cluster_btn = gtk4::Button::builder()
            .label("cluster {…}")
            .css_classes(["nokta-symbol-btn"])
            .build();
        let rank_btn = gtk4::Button::builder()
            .label("{rank=same}")
            .css_classes(["nokta-symbol-btn"])
            .build();
        let quotes_btn = gtk4::Button::builder()
            .label("\"…\"")
            .css_classes(["nokta-symbol-btn"])
            .build();
        let semi_btn = gtk4::Button::builder()
            .label(";")
            .css_classes(["nokta-symbol-btn"])
            .build();

        for btn in [
            &edge_sym_btn,
            &attr_btn,
            &cluster_btn,
            &rank_btn,
            &quotes_btn,
            &semi_btn,
        ] {
            sym_box.append(btn);
        }

        sym_scroll.set_child(Some(&sym_box));
        symbol_revealer.set_child(Some(&sym_scroll));
        root.append(&symbol_revealer);

        let editor = Self {
            root,
            view,
            buffer,
            graph_type_btn,
            scope_label,
            line_label,
            symbol_revealer,
            edge_sym_btn,
            block_renderer,
            font_provider,
            parsed,
            cursor_line,
            error_line,
        };

        editor.set_font_size(initial_font_size);
        editor.rebuild_graph_type_menu();
        editor.wire_symbol_buttons(&attr_btn, &cluster_btn, &rank_btn, &quotes_btn, &semi_btn);
        editor
    }

    fn rebuild_graph_type_menu(&self) {
        let menu = gio::Menu::new();

        let types_sec = gio::Menu::new();
        types_sec.append(
            Some(&t("Directed Graph (digraph)")),
            Some("win.graph-type::digraph"),
        );
        types_sec.append(
            Some(&t("Undirected Graph (graph)")),
            Some("win.graph-type::graph"),
        );
        types_sec.append(
            Some(&t("Strict Directed (strict digraph)")),
            Some("win.graph-type::strict-digraph"),
        );
        types_sec.append(
            Some(&t("Strict Undirected (strict graph)")),
            Some("win.graph-type::strict-graph"),
        );
        menu.append_section(Some(&t("Graph Type")), &types_sec);

        let profiles_sec = gio::Menu::new();
        profiles_sec.append(
            Some(&t("Tree (Hierarchical)")),
            Some("win.graph-type::tree"),
        );
        profiles_sec.append(
            Some(&t("DAG (Acyclic Directed)")),
            Some("win.graph-type::dag"),
        );
        menu.append_section(Some(&t("Structural Profiles")), &profiles_sec);

        let blocks_sec = gio::Menu::new();
        blocks_sec.append(
            Some(&t("Insert Subgraph / Cluster")),
            Some("win.insert-subgraph"),
        );
        menu.append_section(None, &blocks_sec);

        self.graph_type_btn.set_menu_model(Some(&menu));
    }

    fn wire_symbol_buttons(
        &self,
        attr_btn: &gtk4::Button,
        cluster_btn: &gtk4::Button,
        rank_btn: &gtk4::Button,
        quotes_btn: &gtk4::Button,
        semi_btn: &gtk4::Button,
    ) {
        {
            let ed = self.clone();
            self.edge_sym_btn.connect_clicked(move |_| {
                let op = if ed.parsed.borrow().is_undirected {
                    " -- "
                } else {
                    " -> "
                };
                ed.insert_snippet(op, "");
            });
        }
        {
            let ed = self.clone();
            attr_btn.connect_clicked(move |_| {
                ed.insert_snippet(" [label=\"", "\"]");
            });
        }
        {
            let ed = self.clone();
            cluster_btn.connect_clicked(move |_| {
                ed.wrap_selection_or_insert_subgraph();
            });
        }
        {
            let ed = self.clone();
            rank_btn.connect_clicked(move |_| {
                ed.insert_snippet("{ rank=same; ", " }");
            });
        }
        {
            let ed = self.clone();
            quotes_btn.connect_clicked(move |_| {
                ed.insert_snippet("\"", "\"");
            });
        }
        {
            let ed = self.clone();
            semi_btn.connect_clicked(move |_| {
                ed.insert_snippet(";", "");
            });
        }
    }

    /// Wraps selected editor lines in a unique `subgraph cluster_N { ... }` block,
    /// or inserts a new subgraph block in the active scope when nothing is selected.
    pub fn wrap_selection_or_insert_subgraph(&self) {
        let src = self.text();
        let cluster_id = patcher::next_unique_cluster_id(&src);
        let title = t("Sub-Cluster").replace('"', "\\\"");

        if let Some((mut s, mut e)) = self.buffer.selection_bounds() {
            let selected = self.buffer.text(&s, &e, false).to_string();
            if !selected.trim().is_empty() {
                let indented: String = selected
                    .lines()
                    .map(|l| {
                        if l.trim().is_empty() {
                            String::new()
                        } else {
                            format!("    {}", l.trim_start())
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let wrapped = format!(
                    "  subgraph {cluster_id} {{\n    label=\"{title}\";\n{indented}\n  }}\n"
                );
                self.buffer.begin_user_action();
                self.buffer.delete(&mut s, &mut e);
                self.buffer.insert(&mut s, &wrapped);
                self.buffer.end_user_action();
                self.view.grab_focus();
                return;
            }
        }

        let patched = patcher::insert_subgraph_in_scope(&src, self.cursor_line(), &t("Sub-Cluster"));
        if patched != src {
            self.set_text_atomic(&patched);
        }
    }

    pub fn insert_snippet(&self, before: &str, after: &str) {
        self.buffer.begin_user_action();
        let selected = self
            .buffer
            .selection_bounds()
            .map(|(mut s, mut e)| {
                let txt = self.buffer.text(&s, &e, false).to_string();
                self.buffer.delete(&mut s, &mut e);
                txt
            })
            .unwrap_or_default();

        let insert_mark = self.buffer.get_insert();
        let mut iter = self.buffer.iter_at_mark(&insert_mark);
        self.buffer.insert(&mut iter, before);
        let cursor_offset = iter.offset();
        if !selected.is_empty() {
            self.buffer.insert(&mut iter, &selected);
        }
        let final_offset = iter.offset();
        if !after.is_empty() {
            self.buffer.insert(&mut iter, after);
        }
        let target_iter = self.buffer.iter_at_offset(if selected.is_empty() {
            cursor_offset
        } else {
            final_offset
        });
        self.buffer.place_cursor(&target_iter);
        self.buffer.end_user_action();
        self.view.grab_focus();
    }

    pub fn text(&self) -> String {
        let start = self.buffer.start_iter();
        let end = self.buffer.end_iter();
        self.buffer.text(&start, &end, false).to_string()
    }

    /// Replaces the entire buffer inside a single Undo/Redo user action.
    pub fn set_text_atomic(&self, new_text: &str) {
        let cur_line = self.cursor_line();
        self.buffer.begin_user_action();
        let mut start = self.buffer.start_iter();
        let mut end = self.buffer.end_iter();
        self.buffer.delete(&mut start, &mut end);
        self.buffer.insert(&mut start, new_text);
        self.buffer.end_user_action();

        if let Some(it) = self.buffer.iter_at_line(cur_line.saturating_sub(1) as i32) {
            self.buffer.place_cursor(&it);
        }
    }

    /// Replaces text cleanly when loading a new file or template (resets undo history).
    pub fn set_text_fresh(&self, new_text: &str) {
        self.buffer.begin_irreversible_action();
        self.buffer.set_text(new_text);
        self.buffer.end_irreversible_action();
        let start = self.buffer.start_iter();
        self.buffer.place_cursor(&start);
    }

    pub fn cursor_line(&self) -> usize {
        let mark = self.buffer.get_insert();
        let iter = self.buffer.iter_at_mark(&mark);
        (iter.line() as usize) + 1
    }

    pub fn jump_to_line(&self, line_1_indexed: usize) {
        let target_idx = line_1_indexed.saturating_sub(1) as i32;
        if let Some(mut start_it) = self.buffer.iter_at_line(target_idx) {
            let mut end_it = start_it;
            end_it.forward_to_line_end();
            self.buffer.select_range(&start_it, &end_it);
            self.view.scroll_to_iter(&mut start_it, 0.15, false, 0.0, 0.5);
        }
    }

    pub fn set_font_size(&self, pt: u32) {
        let clamped = pt.clamp(8, 28);
        self.font_provider
            .load_from_string(&format!("textview.nokta-editor-view {{ font-size: {clamped}pt; }}"));
    }

    pub fn set_symbol_bar_visible(&self, visible: bool) {
        self.symbol_revealer.set_reveal_child(visible);
    }

    pub fn is_symbol_bar_visible(&self) -> bool {
        self.symbol_revealer.reveals_child()
    }

    pub fn set_error_line(&self, line: Option<usize>) {
        self.error_line.set(line);
        self.block_renderer.queue_draw();
    }

    pub fn update_analysis(&self, parsed: ParsedDot) {
        let undirected = parsed.is_undirected;
        let header_kw = parsed.header_kind.keyword();
        *self.parsed.borrow_mut() = parsed;
        self.graph_type_btn.set_label(header_kw);
        self.edge_sym_btn
            .set_label(if undirected { "--" } else { "->" });
        self.refresh_cursor_indicators();
    }

    pub fn refresh_cursor_indicators(&self) {
        let line_no = self.cursor_line();
        self.cursor_line.set(line_no);
        let breadcrumb = self.parsed.borrow().scope_breadcrumb(line_no);
        self.scope_label.set_label(&breadcrumb);
        self.line_label
            .set_label(&tf("Line {line}", &[("line", &line_no.to_string())]));
        self.block_renderer.queue_draw();
    }

    pub fn connect_cursor_moved<F: Fn(usize, Option<String>) + 'static>(&self, f: F) {
        let ed = self.clone();
        self.buffer.connect_cursor_position_notify(move |_| {
            ed.refresh_cursor_indicators();
            let ln = ed.cursor_line();
            let cluster = ed.parsed.borrow().active_cluster_for_line(ln);
            f(ln, cluster);
        });
    }

    pub fn undo(&self) {
        if self.buffer.can_undo() {
            self.buffer.undo();
        }
    }

    pub fn redo(&self) {
        if self.buffer.can_redo() {
            self.buffer.redo();
        }
    }

    pub fn refresh_translations(&self) {
        self.rebuild_graph_type_menu();
        self.graph_type_btn.set_tooltip_text(Some(&t("Graph Type")));
        let line_no = self.cursor_line();
        self.line_label
            .set_label(&tf("Line {line}", &[("line", &line_no.to_string())]));
    }
}

fn apply_adwaita_scheme(buffer: &sourceview5::Buffer) {
    let scheme_mgr = sourceview5::StyleSchemeManager::default();
    let is_dark = adw::StyleManager::default().is_dark();
    let candidates = if is_dark {
        ["Adwaita-dark", "classic-dark", "oblivion"]
    } else {
        ["Adwaita", "classic", "tango"]
    };
    for name in candidates {
        if let Some(scheme) = scheme_mgr.scheme(name) {
            buffer.set_style_scheme(Some(&scheme));
            return;
        }
    }
}

/// Helper to run a closure once on the next idle tick when needed.
#[allow(dead_code)]
pub fn schedule_idle<F: FnOnce() + 'static>(f: F) {
    glib::idle_add_local_once(f);
}
