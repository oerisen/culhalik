use crate::config;
use crate::diagnostics::GRAPHVIZ_ENGINES;
use crate::dot::parser::{DotHeaderKind, GraphTypeChoice, parse_dot};
use crate::dot::patcher;
use crate::dot::templates::{TEMPLATES, template_source};
use crate::i18n::{t, tf};
use crate::renderer::graphviz::{RenderError, render_dot};
use crate::renderer::svg_map::SvgDocument;
use crate::settings::AppSettings;
use crate::ui::canvas::{CanvasAction, CanvasTool, DotCanvas};
use crate::ui::editor::DotEditor;
use crate::ui::{about_dialog, help_dialog, preferences, shortcuts_dialog};
use adw::prelude::*;
use gtk4::{gio, glib};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

#[derive(Clone)]
pub struct CulhalikWindow {
    pub window: adw::ApplicationWindow,
    toast_overlay: adw::ToastOverlay,
    window_title: adw::WindowTitle,
    open_split: adw::SplitButton,
    save_btn: gtk4::Button,
    undo_btn: gtk4::Button,
    redo_btn: gtk4::Button,
    btn_view_editor: gtk4::ToggleButton,
    btn_view_preview: gtk4::ToggleButton,
    btn_view_both: gtk4::ToggleButton,
    view_mode_action: gio::SimpleAction,
    engine_dropdown: gtk4::DropDown,
    export_btn: gtk4::MenuButton,
    primary_menu_btn: gtk4::MenuButton,
    error_banner: adw::Banner,
    wide_paned: gtk4::Paned,
    narrow_stack: adw::ViewStack,
    code_page: adw::ViewStackPage,
    preview_page: adw::ViewStackPage,
    editor: DotEditor,
    canvas: DotCanvas,
    settings: Rc<RefCell<AppSettings>>,
    current_file: Rc<RefCell<Option<PathBuf>>>,
    current_header_kind: Rc<Cell<DotHeaderKind>>,
    current_view_mode: Rc<RefCell<String>>,
    saved_paned_pos: Rc<Cell<i32>>,
    is_narrow: Rc<Cell<bool>>,
    suppress_view_mode_signals: Rc<Cell<bool>>,
    is_modified: Rc<Cell<bool>>,
    suppress_modified: Rc<Cell<bool>>,
    inspector_snapshot: Rc<RefCell<Option<String>>>,
    inspector_was_modified: Rc<Cell<bool>>,
    inspector_dirty: Rc<Cell<bool>>,
    debounce_source: Rc<RefCell<Option<glib::SourceId>>>,
    error_grace_source: Rc<RefCell<Option<glib::SourceId>>>,
    render_rev: Rc<Cell<u64>>,
    force_close: Rc<Cell<bool>>,
}

impl CulhalikWindow {
    pub fn new(app: &adw::Application, settings: Rc<RefCell<AppSettings>>) -> Self {
        let initial_settings = settings.borrow().clone();

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title(config::APP_NAME)
            .default_width(1220)
            .default_height(780)
            .width_request(360)
            .height_request(480)
            .build();

        let toast_overlay = adw::ToastOverlay::new();
        let toolbar_view = adw::ToolbarView::new();

        // 1. GNOME HIG HeaderBar
        let header = adw::HeaderBar::new();

        let open_split = adw::SplitButton::builder()
            .icon_name("document-open-symbolic")
            .tooltip_text(t("Open"))
            .action_name("win.open")
            .build();
        header.pack_start(&open_split);

        let save_btn = gtk4::Button::builder()
            .icon_name("document-save-symbolic")
            .tooltip_text(t("Save"))
            .action_name("win.save")
            .build();
        header.pack_start(&save_btn);

        let undo_redo_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["linked"])
            .build();
        let undo_btn = gtk4::Button::builder()
            .icon_name("edit-undo-symbolic")
            .tooltip_text(t("Undo"))
            .action_name("win.undo")
            .build();
        let redo_btn = gtk4::Button::builder()
            .icon_name("edit-redo-symbolic")
            .tooltip_text(t("Redo"))
            .action_name("win.redo")
            .build();
        undo_redo_box.append(&undo_btn);
        undo_redo_box.append(&redo_btn);
        header.pack_start(&undo_redo_box);

        let window_title = adw::WindowTitle::builder()
            .title(t("Untitled.dot"))
            .subtitle("digraph · dot")
            .build();
        header.set_title_widget(Some(&window_title));

        let primary_menu_btn = gtk4::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .primary(true)
            .build();
        header.pack_end(&primary_menu_btn);

        let export_btn = gtk4::MenuButton::builder()
            .icon_name("document-send-symbolic")
            .tooltip_text(t("Export"))
            .build();
        header.pack_end(&export_btn);

        let engine_dropdown = gtk4::DropDown::from_strings(GRAPHVIZ_ENGINES);
        engine_dropdown.set_tooltip_text(Some(&t("Layout Engine")));
        let initial_eng_idx = GRAPHVIZ_ENGINES
            .iter()
            .position(|e| *e == initial_settings.layout_engine)
            .unwrap_or(0) as u32;
        engine_dropdown.set_selected(initial_eng_idx);
        header.pack_end(&engine_dropdown);

        // Linked segmented view-mode switcher (Editor | Preview | Both) for wide screens
        let view_mode_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["linked"])
            .build();
        let btn_view_editor = gtk4::ToggleButton::builder()
            .icon_name("document-edit-symbolic")
            .tooltip_text(format!("{} (Alt+1)", t("Editor")))
            .build();
        let btn_view_preview = gtk4::ToggleButton::builder()
            .icon_name("image-x-generic-symbolic")
            .group(&btn_view_editor)
            .tooltip_text(format!("{} (Alt+2)", t("Viewer")))
            .build();
        let btn_view_both = gtk4::ToggleButton::builder()
            .icon_name("view-dual-symbolic")
            .group(&btn_view_editor)
            .active(true)
            .tooltip_text(format!("{} (Alt+3)", t("Both")))
            .build();
        view_mode_box.append(&btn_view_editor);
        view_mode_box.append(&btn_view_preview);
        view_mode_box.append(&btn_view_both);
        header.pack_end(&view_mode_box);

        toolbar_view.add_top_bar(&header);

        // 2. Delayed Error Diagnostics AdwBanner with Quick-Fix Action
        let error_banner = adw::Banner::builder()
            .revealed(false)
            .button_label(t("Fix Missing Braces"))
            .build();
        toolbar_view.add_top_bar(&error_banner);

        // 3. Editor & Canvas Components
        let editor = DotEditor::new(
            initial_settings.editor_font_size,
            initial_settings.show_symbol_bar,
        );
        let canvas = DotCanvas::new();

        // 4. Adaptive Workspace (Wide: Side-by-Side Paned | Narrow < 720sp: AdwViewStack + Bottom SwitcherBar)
        let mode_stack = gtk4::Stack::builder()
            .hexpand(true)
            .vexpand(true)
            .build();

        let wide_paned = gtk4::Paned::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .wide_handle(true)
            .shrink_start_child(false)
            .shrink_end_child(false)
            .position(500)
            .start_child(&editor.root)
            .end_child(&canvas.root)
            .build();
        mode_stack.add_named(&wide_paned, Some("wide"));

        let narrow_stack = adw::ViewStack::builder()
            .hexpand(true)
            .vexpand(true)
            .build();
        let code_holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let preview_holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let code_page = narrow_stack.add_titled_with_icon(
            &code_holder,
            Some("code"),
            &t("Code"),
            "text-x-generic-symbolic",
        );
        let preview_page = narrow_stack.add_titled_with_icon(
            &preview_holder,
            Some("preview"),
            &t("Preview"),
            "image-x-generic-symbolic",
        );
        mode_stack.add_named(&narrow_stack, Some("narrow"));
        mode_stack.set_visible_child_name("wide");

        let switcher_bar = adw::ViewSwitcherBar::builder()
            .stack(&narrow_stack)
            .reveal(false)
            .build();
        toolbar_view.add_bottom_bar(&switcher_bar);
        toolbar_view.set_content(Some(&mode_stack));

        let initial_view_mode = normalize_view_mode(&initial_settings.view_mode).to_string();
        let current_view_mode = Rc::new(RefCell::new(initial_view_mode.clone()));
        let saved_paned_pos = Rc::new(Cell::new(500));
        let is_narrow = Rc::new(Cell::new(false));
        let view_mode_action = gio::SimpleAction::new_stateful(
            "view-mode",
            Some(glib::VariantTy::STRING),
            &initial_view_mode.to_variant(),
        );

        // Breakpoint for GNOME HIG Adaptiveness (mobile / tiled half-screen)
        let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            720.0,
            adw::LengthUnit::Sp,
        ));
        {
            let wide_paned = wide_paned.clone();
            let code_holder = code_holder.clone();
            let preview_holder = preview_holder.clone();
            let ed_root = editor.root.clone();
            let cv_root = canvas.root.clone();
            let canvas = canvas.clone();
            let mode_stack = mode_stack.clone();
            let narrow_stack = narrow_stack.clone();
            let switcher_bar = switcher_bar.clone();
            let view_mode_box = view_mode_box.clone();
            let is_narrow = is_narrow.clone();
            let saved_paned_pos = saved_paned_pos.clone();
            let current_view_mode = current_view_mode.clone();
            breakpoint.connect_apply(move |_| {
                if ed_root.is_visible() && cv_root.is_visible() {
                    let pos = wide_paned.position();
                    if pos > 100 {
                        saved_paned_pos.set(pos);
                    }
                }
                is_narrow.set(true);
                view_mode_box.set_visible(false);
                wide_paned.set_start_child(gtk4::Widget::NONE);
                wide_paned.set_end_child(gtk4::Widget::NONE);
                ed_root.set_visible(true);
                cv_root.set_visible(true);
                code_holder.append(&ed_root);
                preview_holder.append(&cv_root);
                if current_view_mode.borrow().as_str() == "preview" {
                    narrow_stack.set_visible_child_name("preview");
                } else {
                    narrow_stack.set_visible_child_name("code");
                }
                mode_stack.set_visible_child_name("narrow");
                switcher_bar.set_reveal(true);
                canvas.request_reconcile();
            });
        }
        {
            let wide_paned = wide_paned.clone();
            let code_holder = code_holder.clone();
            let preview_holder = preview_holder.clone();
            let ed_root = editor.root.clone();
            let cv_root = canvas.root.clone();
            let canvas = canvas.clone();
            let mode_stack = mode_stack.clone();
            let switcher_bar = switcher_bar.clone();
            let view_mode_box = view_mode_box.clone();
            let is_narrow = is_narrow.clone();
            let saved_paned_pos = saved_paned_pos.clone();
            let current_view_mode = current_view_mode.clone();
            breakpoint.connect_unapply(move |_| {
                is_narrow.set(false);
                view_mode_box.set_visible(true);
                code_holder.remove(&ed_root);
                preview_holder.remove(&cv_root);
                wide_paned.set_start_child(Some(&ed_root));
                wide_paned.set_end_child(Some(&cv_root));
                switcher_bar.set_reveal(false);
                mode_stack.set_visible_child_name("wide");
                match current_view_mode.borrow().as_str() {
                    "editor" => {
                        ed_root.set_visible(true);
                        cv_root.set_visible(false);
                    }
                    "preview" => {
                        ed_root.set_visible(false);
                        cv_root.set_visible(true);
                    }
                    _ => {
                        ed_root.set_visible(true);
                        cv_root.set_visible(true);
                        wide_paned.set_position(saved_paned_pos.get().max(240));
                    }
                }
                canvas.request_reconcile();
            });
        }
        window.add_breakpoint(breakpoint);

        toast_overlay.set_child(Some(&toolbar_view));
        window.set_content(Some(&toast_overlay));

        let win = Self {
            window,
            toast_overlay,
            window_title,
            open_split,
            save_btn,
            undo_btn,
            redo_btn,
            btn_view_editor,
            btn_view_preview,
            btn_view_both,
            view_mode_action,
            engine_dropdown,
            export_btn,
            primary_menu_btn,
            error_banner,
            wide_paned,
            narrow_stack,
            code_page,
            preview_page,
            editor,
            canvas,
            settings,
            current_file: Rc::new(RefCell::new(None)),
            current_header_kind: Rc::new(Cell::new(DotHeaderKind::Digraph)),
            current_view_mode,
            saved_paned_pos,
            is_narrow,
            suppress_view_mode_signals: Rc::new(Cell::new(false)),
            is_modified: Rc::new(Cell::new(false)),
            suppress_modified: Rc::new(Cell::new(false)),
            inspector_snapshot: Rc::new(RefCell::new(None)),
            inspector_was_modified: Rc::new(Cell::new(false)),
            inspector_dirty: Rc::new(Cell::new(false)),
            debounce_source: Rc::new(RefCell::new(None)),
            error_grace_source: Rc::new(RefCell::new(None)),
            render_rev: Rc::new(Cell::new(0)),
            force_close: Rc::new(Cell::new(false)),
        };

        win.rebuild_menus();
        win.setup_actions();
        win.wire_signals();
        win.apply_view_mode(&initial_view_mode, false);

        // Load localized default template cleanly on startup
        win.load_template("workflow");
        win
    }

    pub fn present(&self) {
        self.window.present();
        let should_show_welcome = {
            let mut s = self.settings.borrow_mut();
            if !s.first_run_shown {
                s.first_run_shown = true;
                s.save();
                true
            } else {
                false
            }
        };
        if should_show_welcome {
            let win_c = self.window.clone();
            gtk4::glib::idle_add_local_once(move || {
                help_dialog::show(&win_c);
            });
        }
    }

    fn clear_inspector_session(&self) {
        self.inspector_snapshot.borrow_mut().take();
        self.inspector_dirty.set(false);
    }

    pub fn open_path(&self, path: PathBuf) {
        match fs::read_to_string(&path) {
            Ok(content) => {
                self.clear_inspector_session();
                self.suppress_modified.set(true);
                self.editor.set_text_fresh(&content);
                self.suppress_modified.set(false);
                *self.current_file.borrow_mut() = Some(path);
                self.is_modified.set(false);
                self.update_title();
                self.canvas.request_auto_fit();
                self.trigger_immediate_render();
            }
            Err(err) => {
                self.show_toast(&tf("Failed to save file: {err}", &[("err", &err.to_string())]));
            }
        }
    }

    fn active_engine(&self) -> String {
        GRAPHVIZ_ENGINES
            .get(self.engine_dropdown.selected() as usize)
            .copied()
            .unwrap_or("dot")
            .to_string()
    }

    fn update_title(&self) {
        let name = self
            .current_file
            .borrow()
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| t("Untitled.dot"));
        let prefix = if self.is_modified.get() { "• " } else { "" };
        self.window_title.set_title(&format!("{prefix}{name}"));
        self.window_title.set_subtitle(&format!(
            "{} · {}",
            self.current_header_kind.get().keyword(),
            self.active_engine()
        ));
    }

    fn show_toast(&self, msg: &str) {
        self.toast_overlay.add_toast(adw::Toast::new(msg));
    }

    fn apply_view_mode(&self, mode: &str, persist: bool) {
        let normalized = normalize_view_mode(mode);
        *self.current_view_mode.borrow_mut() = normalized.to_string();
        self.view_mode_action.set_state(&normalized.to_variant());

        self.suppress_view_mode_signals.set(true);
        match normalized {
            "editor" => self.btn_view_editor.set_active(true),
            "preview" => self.btn_view_preview.set_active(true),
            _ => self.btn_view_both.set_active(true),
        }
        self.suppress_view_mode_signals.set(false);

        if persist {
            let mut s = self.settings.borrow_mut();
            s.view_mode = normalized.to_string();
            s.save();
        }

        if self.is_narrow.get() {
            match normalized {
                "editor" => self.narrow_stack.set_visible_child_name("code"),
                "preview" => {
                    self.narrow_stack.set_visible_child_name("preview");
                    self.canvas.request_reconcile();
                }
                _ => {}
            }
            return;
        }

        if self.editor.root.is_visible() && self.canvas.root.is_visible() {
            let pos = self.wide_paned.position();
            if pos > 100 {
                self.saved_paned_pos.set(pos);
            }
        }

        match normalized {
            "editor" => {
                self.editor.root.set_visible(true);
                self.canvas.root.set_visible(false);
                self.editor.view.grab_focus();
            }
            "preview" => {
                self.editor.root.set_visible(false);
                self.canvas.root.set_visible(true);
                self.canvas.request_reconcile();
            }
            _ => {
                self.editor.root.set_visible(true);
                self.canvas.root.set_visible(true);
                self.wide_paned
                    .set_position(self.saved_paned_pos.get().max(240));
                self.canvas.request_reconcile();
            }
        }
    }

    fn apply_graph_type(&self, choice: GraphTypeChoice) {
        let src = self.editor.text();
        let (patched, toast_msg, force_dot_engine) = match choice {
            GraphTypeChoice::Digraph => (
                patcher::convert_graph_kind(&src, DotHeaderKind::Digraph),
                tf("Graph type changed to {kind}", &[("kind", "digraph")]),
                false,
            ),
            GraphTypeChoice::Graph => (
                patcher::convert_graph_kind(&src, DotHeaderKind::Graph),
                tf("Graph type changed to {kind}", &[("kind", "graph")]),
                false,
            ),
            GraphTypeChoice::StrictDigraph => (
                patcher::convert_graph_kind(&src, DotHeaderKind::StrictDigraph),
                tf("Graph type changed to {kind}", &[("kind", "strict digraph")]),
                false,
            ),
            GraphTypeChoice::StrictGraph => (
                patcher::convert_graph_kind(&src, DotHeaderKind::StrictGraph),
                tf("Graph type changed to {kind}", &[("kind", "strict graph")]),
                false,
            ),
            GraphTypeChoice::Tree => {
                let out = patcher::apply_tree_profile(&src);
                let parsed = parse_dot(&out);
                let msg = if let Some((from, to)) = parsed.detect_directed_cycle() {
                    tf(
                        "Tree warning: cycle detected ({from} -> {to})",
                        &[("from", &from), ("to", &to)],
                    )
                } else if let Some(node) = parsed.multi_parent_node() {
                    tf(
                        "Tree warning: node '{node}' has multiple parents",
                        &[("node", &node)],
                    )
                } else {
                    t("Tree profile applied (hierarchical dot)")
                };
                (out, msg, true)
            }
            GraphTypeChoice::Dag => {
                let (out, cycle) = patcher::apply_dag_profile(&src);
                let msg = if let Some((from, to)) = cycle {
                    tf(
                        "DAG warning: cycle detected ({from} -> {to})",
                        &[("from", &from), ("to", &to)],
                    )
                } else {
                    t("DAG verified — no cycles detected")
                };
                (out, msg, true)
            }
        };

        if force_dot_engine && self.engine_dropdown.selected() != 0 {
            self.engine_dropdown.set_selected(0);
        }
        if patched != src {
            self.editor.set_text_atomic(&patched);
            self.trigger_immediate_render();
        } else {
            self.update_title();
        }
        self.show_toast(&toast_msg);
    }

    fn insert_subgraph(&self) {
        self.editor.wrap_selection_or_insert_subgraph();
        self.trigger_immediate_render();
    }

    fn rebuild_menus(&self) {
        // Open SplitButton menu: New Document, Save As, Templates
        let open_menu = gio::Menu::new();
        let file_sec = gio::Menu::new();
        file_sec.append(Some(&t("New Document")), Some("win.new"));
        file_sec.append(Some(&t("Save As…")), Some("win.save-as"));
        open_menu.append_section(None, &file_sec);

        let tpl_sec = gio::Menu::new();
        for tpl in TEMPLATES {
            tpl_sec.append(
                Some(&t(tpl.title_key)),
                Some(&format!("win.load-template::{}", tpl.id)),
            );
        }
        open_menu.append_section(Some(&t("Templates")), &tpl_sec);
        self.open_split.set_menu_model(Some(&open_menu));

        // Export MenuButton
        let export_menu = gio::Menu::new();
        export_menu.append(Some(&t("Export SVG…")), Some("win.export-svg"));
        export_menu.append(Some(&t("Export PNG…")), Some("win.export-png"));
        export_menu.append(Some(&t("Export PDF…")), Some("win.export-pdf"));
        self.export_btn.set_menu_model(Some(&export_menu));

        // Primary Menu (GNOME HIG)
        let primary_menu = gio::Menu::new();

        let mode_sec = gio::Menu::new();
        mode_sec.append(Some(&t("Editor")), Some("win.view-mode::editor"));
        mode_sec.append(Some(&t("Viewer")), Some("win.view-mode::preview"));
        mode_sec.append(Some(&t("Both")), Some("win.view-mode::both"));
        primary_menu.append_section(Some(&t("View Mode")), &mode_sec);

        let view_sec = gio::Menu::new();
        view_sec.append(Some(&t("Toggle Symbol Bar")), Some("win.toggle-symbol-bar"));
        primary_menu.append_section(None, &view_sec);

        let app_sec = gio::Menu::new();
        app_sec.append(Some(&t("Preferences")), Some("win.preferences"));
        app_sec.append(Some(&t("Keyboard Shortcuts")), Some("win.shortcuts"));
        app_sec.append(Some(&t("Help & Environment")), Some("win.help"));
        app_sec.append(Some(&t("Support Education…")), Some("win.donate"));
        app_sec.append(Some(&t("About Culhalik")), Some("win.about"));
        primary_menu.append_section(None, &app_sec);
        self.primary_menu_btn.set_menu_model(Some(&primary_menu));
    }

    fn refresh_translations(&self) {
        self.rebuild_menus();
        self.open_split.set_tooltip_text(Some(&t("Open")));
        self.save_btn.set_tooltip_text(Some(&t("Save")));
        self.undo_btn.set_tooltip_text(Some(&t("Undo")));
        self.redo_btn.set_tooltip_text(Some(&t("Redo")));
        self.btn_view_editor
            .set_tooltip_text(Some(&format!("{} (Alt+1)", t("Editor"))));
        self.btn_view_preview
            .set_tooltip_text(Some(&format!("{} (Alt+2)", t("Viewer"))));
        self.btn_view_both
            .set_tooltip_text(Some(&format!("{} (Alt+3)", t("Both"))));
        self.engine_dropdown
            .set_tooltip_text(Some(&t("Layout Engine")));
        self.export_btn.set_tooltip_text(Some(&t("Export")));
        self.error_banner
            .set_button_label(Some(&t("Fix Missing Braces")));
        self.code_page.set_title(Some(&t("Code")));
        self.preview_page.set_title(Some(&t("Preview")));
        self.editor.refresh_translations();
        self.canvas.refresh_translations();
        self.update_title();
    }

    fn setup_actions(&self) {
        // Simple window actions
        let add_simple = |name: &str, cb: Box<dyn Fn(&CulhalikWindow)>| {
            let action = gio::SimpleAction::new(name, None);
            let win = self.clone();
            action.connect_activate(move |_, _| cb(&win));
            self.window.add_action(&action);
        };

        add_simple("new", Box::new(|w| w.confirm_then(|w| w.new_document())));
        add_simple("open", Box::new(|w| w.confirm_then(|w| w.open_file_dialog())));
        add_simple("save", Box::new(|w| w.save_current(false)));
        add_simple("save-as", Box::new(|w| w.save_current(true)));
        add_simple("export-svg", Box::new(|w| w.export_dialog("svg")));
        add_simple("export-png", Box::new(|w| w.export_dialog("png")));
        add_simple("export-pdf", Box::new(|w| w.export_dialog("pdf")));
        add_simple("undo", Box::new(|w| w.editor.undo()));
        add_simple("redo", Box::new(|w| w.editor.redo()));
        add_simple(
            "toggle-symbol-bar",
            Box::new(|w| {
                let next = !w.editor.is_symbol_bar_visible();
                w.editor.set_symbol_bar_visible(next);
                let mut s = w.settings.borrow_mut();
                s.show_symbol_bar = next;
                s.save();
            }),
        );
        add_simple("view-editor", Box::new(|w| w.apply_view_mode("editor", true)));
        add_simple("view-preview", Box::new(|w| w.apply_view_mode("preview", true)));
        add_simple("view-both", Box::new(|w| w.apply_view_mode("both", true)));
        add_simple("insert-subgraph", Box::new(|w| w.insert_subgraph()));
        add_simple("tool-select", Box::new(|w| w.canvas.set_tool(CanvasTool::Select)));
        add_simple("tool-add-node", Box::new(|w| w.canvas.set_tool(CanvasTool::AddNode)));
        add_simple("tool-connect", Box::new(|w| w.canvas.set_tool(CanvasTool::ConnectEdge)));
        add_simple("zoom-in", Box::new(|w| w.canvas.zoom_in()));
        add_simple("zoom-out", Box::new(|w| w.canvas.zoom_out()));
        add_simple("zoom-reset", Box::new(|w| w.canvas.reset_zoom()));
        add_simple("help", Box::new(|w| help_dialog::show(&w.window)));
        add_simple("shortcuts", Box::new(|w| shortcuts_dialog::show(&w.window)));
        add_simple("donate", Box::new(|w| help_dialog::show_donate(&w.window)));
        add_simple("about", Box::new(|w| about_dialog::show(&w.window)));
        add_simple(
            "preferences",
            Box::new(|w| {
                let win = w.clone();
                preferences::show(&w.window, w.settings.clone(), move |s, lang_changed| {
                    win.editor.set_font_size(s.editor_font_size);
                    win.editor.set_symbol_bar_visible(s.show_symbol_bar);
                    if lang_changed {
                        win.refresh_translations();
                    }
                    win.trigger_immediate_render();
                });
            }),
        );

        // Stateful view-mode action (renders native radio indicators in Primary Menu)
        {
            let win = self.clone();
            self.view_mode_action.connect_activate(move |_, param| {
                if let Some(mode) = param.and_then(|p| p.str()) {
                    win.apply_view_mode(mode, true);
                }
            });
        }
        self.window.add_action(&self.view_mode_action);

        // Parameterized graph-type action (Editor scope bar & menus)
        let graph_type_action =
            gio::SimpleAction::new("graph-type", Some(glib::VariantTy::STRING));
        {
            let win = self.clone();
            graph_type_action.connect_activate(move |_, param| {
                if let Some(id) = param.and_then(|p| p.str())
                    && let Some(choice) = GraphTypeChoice::from_action_id(id)
                {
                    win.apply_graph_type(choice);
                }
            });
        }
        self.window.add_action(&graph_type_action);

        // Parameterized template action
        let tpl_action = gio::SimpleAction::new("load-template", Some(glib::VariantTy::STRING));
        {
            let win = self.clone();
            tpl_action.connect_activate(move |_, param| {
                if let Some(id) = param.and_then(|p| p.str()).map(ToString::to_string) {
                    win.confirm_then(move |w| w.load_template(&id));
                }
            });
        }
        self.window.add_action(&tpl_action);
    }

    fn wire_signals(&self) {
        // 1. Keypress -> 150ms Debounce Live Preview
        {
            let win = self.clone();
            self.editor.buffer.connect_changed(move |_| {
                let src = win.editor.text();
                let parsed = parse_dot(&src);
                let header_changed = win.current_header_kind.replace(parsed.header_kind)
                    != parsed.header_kind;
                if !win.suppress_modified.get() {
                    win.is_modified.set(true);
                    win.update_title();
                } else if header_changed {
                    win.update_title();
                }
                win.editor.update_analysis(parsed);
                win.schedule_debounced_render();
            });
        }

        // 2. Cursor move -> Bidirectional Scope-to-Canvas Cluster Highlight
        {
            let canvas = self.canvas.clone();
            self.editor.connect_cursor_moved(move |_line, cluster| {
                canvas.set_active_cluster(cluster);
            });
        }

        // 3. HeaderBar segmented View Mode toggles (Editor | Preview | Both)
        {
            let win = self.clone();
            self.btn_view_editor.connect_toggled(move |b| {
                if b.is_active() && !win.suppress_view_mode_signals.get() {
                    win.apply_view_mode("editor", true);
                }
            });
        }
        {
            let win = self.clone();
            self.btn_view_preview.connect_toggled(move |b| {
                if b.is_active() && !win.suppress_view_mode_signals.get() {
                    win.apply_view_mode("preview", true);
                }
            });
        }
        {
            let win = self.clone();
            self.btn_view_both.connect_toggled(move |b| {
                if b.is_active() && !win.suppress_view_mode_signals.get() {
                    win.apply_view_mode("both", true);
                }
            });
        }

        // 4. Layout Engine dropdown change -> immediate render + save preference
        {
            let win = self.clone();
            self.engine_dropdown.connect_selected_notify(move |_| {
                let eng = win.active_engine();
                {
                    let mut s = win.settings.borrow_mut();
                    s.layout_engine = eng;
                    s.save();
                }
                win.update_title();
                win.canvas.request_auto_fit();
                win.trigger_immediate_render();
            });
        }

        // 5. Error Banner One-Click Quick-Fix (Fix Missing Braces)
        {
            let win = self.clone();
            self.error_banner.connect_button_clicked(move |_| {
                let src = win.editor.text();
                let fixed = patcher::fix_missing_braces(&src);
                if fixed != src {
                    win.editor.set_text_atomic(&fixed);
                    win.trigger_immediate_render();
                }
            });
        }

        // 6. Bidirectional Visual Drawing Actions from Canvas -> Surgical DOT Patcher
        {
            let win = self.clone();
            self.canvas.connect_action(move |action| {
                win.handle_canvas_action(action);
            });
        }

        // 7. Unsaved Changes Protection on Close (AdwAlertDialog)
        {
            let win = self.clone();
            self.window.connect_close_request(move |_| {
                if win.force_close.get() || !win.is_modified.get() {
                    glib::Propagation::Proceed
                } else {
                    win.confirm_then(|w| {
                        w.force_close.set(true);
                        w.window.close();
                    });
                    glib::Propagation::Stop
                }
            });
        }
    }

    fn apply_inspector_preview_patch(&self, base: &str, patched: &str) {
        if self.inspector_snapshot.borrow().is_some() {
            if self.inspector_dirty.get() {
                self.suppress_modified.set(true);
                self.editor.undo();
                self.suppress_modified.set(false);
            }
            if patched == base {
                self.inspector_dirty.set(false);
                self.is_modified.set(self.inspector_was_modified.get());
                self.update_title();
                self.trigger_immediate_render();
            } else {
                self.editor.set_text_atomic(patched);
                self.inspector_dirty.set(true);
                self.trigger_immediate_render();
            }
        } else if patched != base {
            self.editor.set_text_atomic(patched);
            self.trigger_immediate_render();
        }
    }

    fn handle_canvas_action(&self, action: CanvasAction) {
        let src = self.editor.text();
        let cursor_line = self.editor.cursor_line();

        let patched = match action {
            CanvasAction::SelectElementLine(line) => {
                self.editor.jump_to_line(line);
                return;
            }
            CanvasAction::InspectorBegin => {
                *self.inspector_snapshot.borrow_mut() = Some(src);
                self.inspector_was_modified.set(self.is_modified.get());
                self.inspector_dirty.set(false);
                return;
            }
            CanvasAction::InspectorCommit => {
                self.clear_inspector_session();
                return;
            }
            CanvasAction::InspectorCancel => {
                let snap = self.inspector_snapshot.borrow_mut().take();
                let was_dirty = self.inspector_dirty.replace(false);
                let was_mod = self.inspector_was_modified.get();
                if was_dirty {
                    self.suppress_modified.set(true);
                    self.editor.undo();
                    if let Some(ref orig) = snap
                        && self.editor.text() != *orig
                    {
                        self.editor.set_text_atomic(orig);
                    }
                    self.suppress_modified.set(false);
                    self.is_modified.set(was_mod);
                    self.update_title();
                    self.trigger_immediate_render();
                }
                return;
            }
            CanvasAction::ChangeGraphType(choice) => {
                self.apply_graph_type(choice);
                return;
            }
            CanvasAction::InsertSubgraph => {
                self.insert_subgraph();
                return;
            }
            CanvasAction::AddNode => {
                let new_id = patcher::next_unique_node_id(&src, "node");
                patcher::insert_node_in_scope(
                    &src,
                    cursor_line,
                    &new_id,
                    &t("New Node"),
                    "box",
                    "rounded",
                )
            }
            CanvasAction::ConnectEdge { from, to } => {
                patcher::insert_edge_in_scope(&src, cursor_line, &from, &to, None)
            }
            CanvasAction::PatchNode {
                id,
                label,
                shape,
                style,
                fillcolor,
                fontcolor,
            } => {
                let base = self
                    .inspector_snapshot
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| src.clone());
                let patched = patcher::patch_node_attributes(
                    &base, &id, &label, &shape, &style, &fillcolor, &fontcolor,
                );
                self.apply_inspector_preview_patch(&base, &patched);
                return;
            }
            CanvasAction::PatchEdge {
                from,
                to,
                label,
                style,
            } => {
                let base = self
                    .inspector_snapshot
                    .borrow()
                    .clone()
                    .unwrap_or_else(|| src.clone());
                let patched = patcher::patch_edge_attributes(&base, &from, &to, &label, &style);
                self.apply_inspector_preview_patch(&base, &patched);
                return;
            }
            CanvasAction::DeleteNode(id) => {
                if self.inspector_dirty.replace(false) {
                    self.suppress_modified.set(true);
                    self.editor.undo();
                    self.suppress_modified.set(false);
                }
                self.inspector_snapshot.borrow_mut().take();
                let current = self.editor.text();
                let out = patcher::delete_node(&current, &id);
                if out != current {
                    self.editor.set_text_atomic(&out);
                    self.trigger_immediate_render();
                }
                return;
            }
            CanvasAction::DeleteEdge { from, to } => {
                if self.inspector_dirty.replace(false) {
                    self.suppress_modified.set(true);
                    self.editor.undo();
                    self.suppress_modified.set(false);
                }
                self.inspector_snapshot.borrow_mut().take();
                let current = self.editor.text();
                let out = patcher::delete_edge(&current, &from, &to);
                if out != current {
                    self.editor.set_text_atomic(&out);
                    self.trigger_immediate_render();
                }
                return;
            }
            CanvasAction::PatchGraphStyle {
                bgcolor,
                fontname,
                fontsize,
            } => patcher::patch_graph_style(&src, &bgcolor, &fontname, fontsize),
            CanvasAction::PatchGraphLayoutOptions {
                splines,
                overlap,
                mode,
            } => patcher::patch_graph_layout_options(&src, &splines, &overlap, &mode),
        };

        if patched != src {
            self.editor.set_text_atomic(&patched);
            self.trigger_immediate_render();
        }
    }

    fn schedule_debounced_render(&self) {
        if let Some(id) = self.debounce_source.borrow_mut().take() {
            id.remove();
        }
        let delay = self.settings.borrow().debounce_ms.max(50);
        self.canvas.set_typing_status(delay);

        let win = self.clone();
        let source_id = glib::timeout_add_local_once(Duration::from_millis(delay as u64), move || {
            win.debounce_source.borrow_mut().take();
            win.dispatch_background_render(true);
        });
        *self.debounce_source.borrow_mut() = Some(source_id);
    }

    fn trigger_immediate_render(&self) {
        if let Some(id) = self.debounce_source.borrow_mut().take() {
            id.remove();
        }
        self.dispatch_background_render(false);
    }

    fn dispatch_background_render(&self, from_typing: bool) {
        let rev = self.render_rev.get().wrapping_add(1);
        self.render_rev.set(rev);

        let src = self.editor.text();
        let engine = self.active_engine();
        let (tx, rx) = futures_channel::oneshot::channel();

        std::thread::spawn(move || {
            let _ = tx.send(render_dot(&src, &engine, "svg"));
        });

        let win = self.clone();
        let src_snapshot = self.editor.text();
        glib::MainContext::default().spawn_local(async move {
            if let Ok(result) = rx.await {
                // Drop stale results from earlier keystrokes
                if win.render_rev.get() != rev {
                    return;
                }
                match result {
                    Ok(ok) => {
                        win.cancel_error_grace();
                        win.error_banner.set_revealed(false);
                        win.editor.set_error_line(None);
                        let parsed = parse_dot(&src_snapshot);
                        match SvgDocument::from_svg_bytes(&ok.bytes) {
                            Ok(doc) => {
                                win.canvas.set_svg(doc, parsed, ok.elapsed_ms);
                            }
                            Err(msg) => {
                                win.present_render_error(
                                    RenderError {
                                        line: None,
                                        message: msg,
                                        binary_missing: false,
                                    },
                                    false,
                                );
                            }
                        }
                    }
                    Err(err) => {
                        win.present_render_error(err, from_typing);
                    }
                }
            }
        });
    }

    fn cancel_error_grace(&self) {
        if let Some(id) = self.error_grace_source.borrow_mut().take() {
            id.remove();
        }
    }

    fn present_render_error(&self, err: RenderError, use_grace_period: bool) {
        self.cancel_error_grace();
        self.canvas.set_dimmed(true);
        self.editor.set_error_line(err.line);

        let parsed = parse_dot(&self.editor.text());
        let has_missing_braces = parsed.missing_close_braces > 0;
        let title = if err.binary_missing {
            t("Graphviz binary not found in PATH")
        } else if has_missing_braces {
            t("Unclosed block brace detected — last valid preview preserved")
        } else if let Some(ln) = err.line {
            tf(
                "Syntax Error (Line {line}): {msg}",
                &[("line", &ln.to_string()), ("msg", &err.message)],
            )
        } else {
            err.message
        };

        let show_now = {
            let banner = self.error_banner.clone();
            move || {
                banner.set_title(&title);
                let fix_lbl = t("Fix Missing Braces");
                banner.set_button_label(if has_missing_braces {
                    Some(fix_lbl.as_str())
                } else {
                    None
                });
                banner.set_revealed(true);
            }
        };

        if use_grace_period && !err.binary_missing {
            // HCI 650ms Error Grace Period: avoid flashing error banner mid-typing
            let grace_store = self.error_grace_source.clone();
            let id = glib::timeout_add_local_once(Duration::from_millis(650), move || {
                grace_store.borrow_mut().take();
                show_now();
            });
            *self.error_grace_source.borrow_mut() = Some(id);
        } else {
            show_now();
        }
    }

    fn new_document(&self) {
        self.clear_inspector_session();
        self.suppress_modified.set(true);
        self.editor.set_text_fresh("digraph G {\n  a -> b;\n}\n");
        self.suppress_modified.set(false);
        *self.current_file.borrow_mut() = None;
        self.is_modified.set(false);
        self.update_title();
        self.canvas.request_auto_fit();
        self.trigger_immediate_render();
    }

    fn load_template(&self, id: &str) {
        self.clear_inspector_session();
        let src = template_source(id);
        if let Some(tpl) = TEMPLATES.iter().find(|t| t.id == id)
            && let Some(idx) = GRAPHVIZ_ENGINES
                .iter()
                .position(|e| *e == tpl.recommended_engine)
        {
            self.engine_dropdown.set_selected(idx as u32);
        }
        self.suppress_modified.set(true);
        self.editor.set_text_fresh(&src);
        self.suppress_modified.set(false);
        *self.current_file.borrow_mut() = None;
        self.is_modified.set(false);
        self.update_title();
        self.canvas.request_auto_fit();
        self.trigger_immediate_render();
    }

    fn confirm_then<F: Fn(&CulhalikWindow) + 'static>(&self, proceed: F) {
        if !self.is_modified.get() {
            proceed(self);
            return;
        }
        let dialog = adw::AlertDialog::builder()
            .heading(t("Save Changes?"))
            .body(t("Unsaved changes in the current DOT diagram will be lost."))
            .build();
        dialog.add_response("cancel", &t("Cancel"));
        dialog.add_response("discard", &t("Discard"));
        dialog.add_response("save", &t("Save"));
        dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        dialog.set_close_response("cancel");

        let win = self.clone();
        dialog.choose(Some(&self.window), gio::Cancellable::NONE, move |resp| {
            match resp.as_str() {
                "discard" => {
                    win.is_modified.set(false);
                    proceed(&win);
                }
                "save" => {
                    win.save_current(false);
                    if !win.is_modified.get() {
                        proceed(&win);
                    }
                }
                _ => {}
            }
        });
    }

    fn open_file_dialog(&self) {
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some("Graphviz DOT (*.dot, *.gv)"));
        filter.add_pattern("*.dot");
        filter.add_pattern("*.gv");
        let filters = gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);

        let dialog = gtk4::FileDialog::builder()
            .title(t("Open DOT File"))
            .filters(&filters)
            .build();

        let win = self.clone();
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                win.open_path(path);
            }
        });
    }

    fn save_current(&self, force_as: bool) {
        let existing = if force_as {
            None
        } else {
            self.current_file.borrow().clone()
        };

        if let Some(path) = existing {
            self.write_dot_to_path(&path);
            return;
        }

        let dialog = gtk4::FileDialog::builder()
            .title(t("Save DOT File"))
            .initial_name(t("Untitled.dot"))
            .build();
        let win = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                win.write_dot_to_path(&path);
            }
        });
    }

    fn write_dot_to_path(&self, path: &PathBuf) {
        match fs::write(path, self.editor.text()) {
            Ok(()) => {
                *self.current_file.borrow_mut() = Some(path.clone());
                self.is_modified.set(false);
                self.update_title();
                self.show_toast(&t("Saved successfully"));
            }
            Err(err) => {
                self.show_toast(&tf("Failed to save file: {err}", &[("err", &err.to_string())]));
            }
        }
    }

    fn export_dialog(&self, fmt: &'static str) {
        let base = self
            .current_file
            .borrow()
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("diagram")
            .to_string();

        let dialog = gtk4::FileDialog::builder()
            .title(t("Export"))
            .initial_name(format!("{base}.{fmt}"))
            .build();

        let win = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path()
            {
                let src = win.editor.text();
                let engine = win.active_engine();
                match render_dot(&src, &engine, fmt) {
                    Ok(rendered) => match fs::write(&path, rendered.bytes) {
                        Ok(()) => win.show_toast(&t("Exported successfully")),
                        Err(e) => win.show_toast(&tf(
                            "Failed to export file: {err}",
                            &[("err", &e.to_string())],
                        )),
                    },
                    Err(e) => win.show_toast(&tf(
                        "Failed to export file: {err}",
                        &[("err", &e.message)],
                    )),
                }
            }
        });
    }
}

fn normalize_view_mode(mode: &str) -> &'static str {
    match mode {
        "editor" => "editor",
        "preview" => "preview",
        _ => "both",
    }
}
