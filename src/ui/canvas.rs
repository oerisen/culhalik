use crate::dot::parser::{
    DotEdge, DotHeaderKind, DotNode, GraphStyle, GraphTypeChoice, ParsedDot, parse_dot,
};
use crate::i18n::{t, tf};
use crate::renderer::svg_map::{ElementKind, HitResult, SvgDocument};
use adw::prelude::*;
use gtk4::{cairo, gdk};
use rsvg::prelude::HandleExt;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasTool {
    Select,
    AddNode,
    ConnectEdge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectedItem {
    Node(String),
    Edge { from: String, to: String },
}

#[derive(Debug, Clone)]
pub enum CanvasAction {
    SelectElementLine(usize),
    InspectorBegin,
    InspectorCommit,
    InspectorCancel,
    AddNode,
    ConnectEdge {
        from: String,
        to: String,
    },
    PatchNode {
        id: String,
        label: String,
        shape: String,
        style: String,
        fillcolor: String,
        fontcolor: String,
    },
    PatchEdge {
        from: String,
        to: String,
        label: String,
        style: String,
    },
    DeleteNode(String),
    DeleteEdge {
        from: String,
        to: String,
    },
    PatchGraphStyle {
        bgcolor: String,
        fontname: String,
        fontsize: u32,
    },
    PatchGraphLayoutOptions {
        splines: String,
        overlap: String,
        mode: String,
    },
    ChangeGraphType(GraphTypeChoice),
    InsertSubgraph,
}

const FONT_FAMILIES: &[&str] = &[
    "Sans",
    "Serif",
    "Monospace",
    "Noto Sans",
    "Adwaita Sans",
    "Cantarell",
];

const SPLINE_VALUES: &[&str] = &["", "spline", "ortho", "polyline", "curved", "line", "none"];
const OVERLAP_VALUES: &[&str] = &["", "prism", "voronoi", "scale", "compress", "false", "true"];
const NEATO_MODE_VALUES: &[&str] = &["", "major", "KK", "hier", "ipsep"];

const ADWAITA_FILL_SWATCHES: &[(&str, &str, &str)] = &[
    ("nokta-swatch-blue", "#dbeafe", "#1e3a8a"),
    ("nokta-swatch-green", "#dcfce7", "#14532d"),
    ("nokta-swatch-yellow", "#fef3c7", "#78350f"),
    ("nokta-swatch-orange", "#ffedd5", "#7c2d12"),
    ("nokta-swatch-red", "#fee2e2", "#7f1d1d"),
    ("nokta-swatch-purple", "#ede9fe", "#4c1d95"),
];

const BG_SWATCHES: &[(&str, &str)] = &[
    ("nokta-bg-white", "#ffffff"),
    ("nokta-bg-light", "#f6f5f4"),
    ("nokta-bg-cream", "#fefce8"),
    ("nokta-bg-slate", "#1e293b"),
];

const MIN_ZOOM: f64 = 0.01;
const MAX_ZOOM: f64 = 8.0;
const CANVAS_PAD_X: f64 = 84.0;
const CANVAS_PAD_Y: f64 = 56.0;

struct CanvasState {
    svg: Option<SvgDocument>,
    parsed: ParsedDot,
    dimmed: bool,
    zoom: f64,
    auto_fit_next: bool,
    pan_active: bool,
    did_pan: bool,
    drag_start_scroll: (f64, f64),
    pinch_start_zoom: f64,
    pointer_view: Option<(f64, f64)>,
    tool: CanvasTool,
    selected: Option<SelectedItem>,
    hovered_node: Option<String>,
    connect_source: Option<String>,
    pointer_svg: Option<(f64, f64)>,
    active_cluster: Option<String>,
    graph_style: GraphStyle,
}

#[derive(Clone)]
pub struct DotCanvas {
    pub root: gtk4::Grid,
    drawing_area: gtk4::DrawingArea,
    hadj: gtk4::Adjustment,
    vadj: gtk4::Adjustment,
    hscrollbar: gtk4::Scrollbar,
    vscrollbar: gtk4::Scrollbar,
    resize_pending: Rc<Cell<bool>>,
    last_viewport: Rc<Cell<(f64, f64)>>,
    state: Rc<RefCell<CanvasState>>,
    action_cb: Rc<RefCell<Option<Box<dyn Fn(CanvasAction)>>>>,
    btn_select: gtk4::ToggleButton,
    btn_add_node: gtk4::ToggleButton,
    btn_connect: gtk4::ToggleButton,
    btn_style: gtk4::MenuButton,
    btn_zoom_in: gtk4::Button,
    btn_zoom_out: gtk4::Button,
    btn_zoom_fit: gtk4::Button,
    zoom_label: gtk4::Label,
    status_pill: gtk4::Label,
    hint_pill: gtk4::Label,
    // Global style & graph type popover controls
    style_popover: gtk4::Popover,
    style_title_label: gtk4::Label,
    graph_type_label: gtk4::Label,
    graph_type_dropdown: gtk4::DropDown,
    btn_add_subgraph: gtk4::Button,
    add_subgraph_content: adw::ButtonContent,
    bg_label: gtk4::Label,
    font_label: gtk4::Label,
    size_label: gtk4::Label,
    font_dropdown: gtk4::DropDown,
    font_size_spin: gtk4::SpinButton,
    layout_routing_label: gtk4::Label,
    splines_label: gtk4::Label,
    splines_dropdown: gtk4::DropDown,
    overlap_label: gtk4::Label,
    overlap_dropdown: gtk4::DropDown,
    neato_mode_label: gtk4::Label,
    neato_mode_dropdown: gtk4::DropDown,
    suppress_style_signals: Rc<Cell<bool>>,
    // Node/edge inspector popover
    inspector: gtk4::Popover,
    insp_badge: gtk4::Label,
    insp_label_entry: gtk4::Entry,
    insp_shape_row: gtk4::Box,
    insp_fill_row: gtk4::Box,
    insp_style_dropdown: gtk4::DropDown,
    insp_shape_buttons: Vec<(String, gtk4::ToggleButton)>,
    insp_fill_val: Rc<RefCell<(String, String)>>,
    insp_shape_val: Rc<RefCell<String>>,
    suppress_insp_signals: Rc<Cell<bool>>,
    insp_resolved: Rc<Cell<bool>>,
    insp_label_caption: gtk4::Label,
    insp_shape_caption: gtk4::Label,
    insp_fill_caption: gtk4::Label,
    insp_style_caption: gtk4::Label,
    insp_delete_btn: gtk4::Button,
    insp_delete_content: adw::ButtonContent,
    insp_cancel_btn: gtk4::Button,
    insp_ok_btn: gtk4::Button,
}

impl DotCanvas {
    pub fn new() -> Self {
        let grid = gtk4::Grid::builder()
            .hexpand(true)
            .vexpand(true)
            .build();

        let overlay = gtk4::Overlay::builder()
            .hexpand(true)
            .vexpand(true)
            .build();

        let drawing_area = gtk4::DrawingArea::builder()
            .hexpand(true)
            .vexpand(true)
            .focusable(true)
            .can_focus(true)
            .css_classes(["nokta-canvas-area"])
            .build();
        overlay.set_child(Some(&drawing_area));

        let hadj = gtk4::Adjustment::new(0.0, 0.0, 1.0, 48.0, 200.0, 1.0);
        let vadj = gtk4::Adjustment::new(0.0, 0.0, 1.0, 48.0, 200.0, 1.0);

        let hscrollbar = gtk4::Scrollbar::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .adjustment(&hadj)
            .hexpand(true)
            .visible(false)
            .build();
        let vscrollbar = gtk4::Scrollbar::builder()
            .orientation(gtk4::Orientation::Vertical)
            .adjustment(&vadj)
            .vexpand(true)
            .visible(false)
            .build();

        grid.attach(&overlay, 0, 0, 1, 1);
        grid.attach(&vscrollbar, 1, 0, 1, 1);
        grid.attach(&hscrollbar, 0, 1, 1, 1);

        let root = overlay;

        let state = Rc::new(RefCell::new(CanvasState {
            svg: None,
            parsed: parse_dot(""),
            dimmed: false,
            zoom: 1.0,
            auto_fit_next: true,
            pan_active: false,
            did_pan: false,
            drag_start_scroll: (0.0, 0.0),
            pinch_start_zoom: 1.0,
            pointer_view: None,
            tool: CanvasTool::Select,
            selected: None,
            hovered_node: None,
            connect_source: None,
            pointer_svg: None,
            active_cluster: None,
            graph_style: GraphStyle::default(),
        }));
        let action_cb: Rc<RefCell<Option<Box<dyn Fn(CanvasAction)>>>> = Rc::new(RefCell::new(None));

        // 1. GNOME HIG Overlaid Inner-Left Vertical OSD Tool Rail
        let rail = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .halign(gtk4::Align::Start)
            .valign(gtk4::Align::Start)
            .margin_start(12)
            .margin_top(12)
            .css_classes(["nokta-osd-rail"])
            .build();

        let btn_select = gtk4::ToggleButton::builder()
            .icon_name("edit-select-symbolic")
            .active(true)
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Select / Inspect (V)"))
            .build();
        let btn_add_node = gtk4::ToggleButton::builder()
            .icon_name("list-add-symbolic")
            .group(&btn_select)
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Add Node (N)"))
            .build();
        let btn_connect = gtk4::ToggleButton::builder()
            .icon_name("insert-link-symbolic")
            .group(&btn_select)
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Connect Edge (E)"))
            .build();

        rail.append(&btn_select);
        rail.append(&btn_add_node);
        rail.append(&btn_connect);
        rail.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        // Global Diagram Style Popover (Background + Font Family + Font Size)
        let suppress_style_signals = Rc::new(Cell::new(false));
        let style_popover = gtk4::Popover::new();
        let style_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .margin_top(10)
            .margin_bottom(10)
            .margin_start(12)
            .margin_end(12)
            .build();

        let style_title_label = gtk4::Label::builder()
            .label(t("Global Diagram Style"))
            .xalign(0.0)
            .css_classes(["heading"])
            .build();
        style_box.append(&style_title_label);

        // Graph Type selector & Subgraph insertion (Graphics-side access)
        let graph_type_label = gtk4::Label::builder()
            .label(t("Graph Type"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        style_box.append(&graph_type_label);

        let graph_type_dropdown =
            gtk4::DropDown::new(Some(graph_type_string_list()), gtk4::Expression::NONE);
        graph_type_dropdown.set_hexpand(true);
        style_box.append(&graph_type_dropdown);

        let add_subgraph_content = adw::ButtonContent::builder()
            .icon_name("list-add-symbolic")
            .label(t("Insert Subgraph / Cluster"))
            .build();
        let btn_add_subgraph = gtk4::Button::builder()
            .child(&add_subgraph_content)
            .hexpand(true)
            .build();
        style_box.append(&btn_add_subgraph);
        style_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        // Background swatches row
        let bg_label = gtk4::Label::builder()
            .label(t("Background"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        style_box.append(&bg_label);

        let bg_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();
        let btn_bg_transparent = gtk4::Button::builder()
            .label("∅")
            .tooltip_text(t("Transparent"))
            .css_classes(["nokta-swatch"])
            .build();
        bg_row.append(&btn_bg_transparent);

        let mut bg_swatch_buttons: Vec<(String, gtk4::Button)> = Vec::new();
        for (css_cls, hex) in BG_SWATCHES {
            let b = gtk4::Button::builder()
                .css_classes(["nokta-swatch", css_cls])
                .tooltip_text(*hex)
                .build();
            bg_row.append(&b);
            bg_swatch_buttons.push(((*hex).to_string(), b));
        }

        let bg_color_dialog = gtk4::ColorDialog::builder().with_alpha(false).build();
        let bg_color_btn = gtk4::ColorDialogButton::new(Some(bg_color_dialog));
        bg_color_btn.set_tooltip_text(Some(&t("Custom Color")));
        bg_row.append(&bg_color_btn);
        style_box.append(&bg_row);

        // Font family & size
        let font_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let font_label = gtk4::Label::builder()
            .label(t("Font Family"))
            .css_classes(["caption", "dim-label"])
            .build();
        let font_dropdown = gtk4::DropDown::from_strings(FONT_FAMILIES);
        font_dropdown.set_hexpand(true);
        font_row.append(&font_label);
        font_row.append(&font_dropdown);
        style_box.append(&font_row);

        let size_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let size_label = gtk4::Label::builder()
            .label(t("Font Size"))
            .css_classes(["caption", "dim-label"])
            .hexpand(true)
            .xalign(0.0)
            .build();
        let font_size_spin = gtk4::SpinButton::with_range(8.0, 28.0, 1.0);
        font_size_spin.set_value(12.0);
        size_row.append(&size_label);
        size_row.append(&font_size_spin);
        style_box.append(&size_row);

        style_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        // Layout & Routing (splines, overlap / GTS triangulation, neato mode / digcola / ipsepcola)
        let layout_routing_label = gtk4::Label::builder()
            .label(t("Layout & Routing"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        style_box.append(&layout_routing_label);

        let splines_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let splines_label = gtk4::Label::builder()
            .label(t("Edge Routing"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        let splines_dropdown =
            gtk4::DropDown::new(Some(splines_string_list()), gtk4::Expression::NONE);
        splines_dropdown.set_hexpand(true);
        splines_row.append(&splines_label);
        splines_row.append(&splines_dropdown);
        style_box.append(&splines_row);

        let overlap_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let overlap_label = gtk4::Label::builder()
            .label(t("Overlap Removal"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        let overlap_dropdown =
            gtk4::DropDown::new(Some(overlap_string_list()), gtk4::Expression::NONE);
        overlap_dropdown.set_hexpand(true);
        overlap_row.append(&overlap_label);
        overlap_row.append(&overlap_dropdown);
        style_box.append(&overlap_row);

        let neato_mode_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let neato_mode_label = gtk4::Label::builder()
            .label(t("Neato Mode"))
            .xalign(0.0)
            .css_classes(["caption", "dim-label"])
            .build();
        let neato_mode_dropdown =
            gtk4::DropDown::new(Some(neato_mode_string_list()), gtk4::Expression::NONE);
        neato_mode_dropdown.set_hexpand(true);
        neato_mode_row.append(&neato_mode_label);
        neato_mode_row.append(&neato_mode_dropdown);
        style_box.append(&neato_mode_row);

        style_popover.set_child(Some(&style_box));

        let btn_style = gtk4::MenuButton::builder()
            .icon_name("preferences-color-symbolic")
            .popover(&style_popover)
            .direction(gtk4::ArrowType::Right)
            .css_classes(["flat"])
            .tooltip_text(t("Global Diagram Style"))
            .build();
        rail.append(&btn_style);
        rail.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

        let btn_zoom_in = gtk4::Button::builder()
            .icon_name("zoom-in-symbolic")
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Zoom In"))
            .build();
        let zoom_label = gtk4::Label::builder()
            .label("100%")
            .css_classes(["caption", "numeric"])
            .build();
        let btn_zoom_out = gtk4::Button::builder()
            .icon_name("zoom-out-symbolic")
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Zoom Out"))
            .build();
        let btn_zoom_fit = gtk4::Button::builder()
            .icon_name("zoom-fit-best-symbolic")
            .focus_on_click(false)
            .css_classes(["flat"])
            .tooltip_text(t("Fit to View"))
            .build();

        rail.append(&btn_zoom_in);
        rail.append(&zoom_label);
        rail.append(&btn_zoom_out);
        rail.append(&btn_zoom_fit);
        root.add_overlay(&rail);

        // 2. Top-Right Sync / Debounce Status Pill
        let status_pill = gtk4::Label::builder()
            .label(tf("Synced ({ms} ms)", &[("ms", "0")]))
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Start)
            .margin_end(12)
            .margin_top(12)
            .css_classes(["nokta-status-pill"])
            .build();
        root.add_overlay(&status_pill);

        // 3. Bottom-Center Subtle Mode Hint Pill
        let hint_pill = gtk4::Label::builder()
            .label(t("Click a node/edge to inspect, or drag from its + port to link"))
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::End)
            .margin_bottom(12)
            .margin_start(64)
            .margin_end(12)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .css_classes(["nokta-status-pill", "dim-label"])
            .build();
        root.add_overlay(&hint_pill);

        // 4. Contextual Node / Edge Inspector GtkPopover (anchored on DrawingArea)
        let inspector = gtk4::Popover::new();
        inspector.set_parent(&drawing_area);
        inspector.set_position(gtk4::PositionType::Top);

        let insp_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(8)
            .margin_top(10)
            .margin_bottom(10)
            .margin_start(12)
            .margin_end(12)
            .build();

        let insp_badge = gtk4::Label::builder()
            .label("node")
            .xalign(0.0)
            .hexpand(true)
            .css_classes(["heading", "monospace"])
            .build();
        insp_box.append(&insp_badge);

        let label_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let insp_label_caption = gtk4::Label::builder()
            .label(t("Label"))
            .css_classes(["caption", "dim-label"])
            .build();
        let insp_label_entry = gtk4::Entry::builder().hexpand(true).width_chars(18).build();
        label_row.append(&insp_label_caption);
        label_row.append(&insp_label_entry);
        insp_box.append(&label_row);

        // Visual Shape Picker Buttons (Recognition over Recall)
        let insp_shape_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(6)
            .build();
        let insp_shape_caption = gtk4::Label::builder()
            .label(t("Shape"))
            .css_classes(["caption", "dim-label"])
            .build();
        insp_shape_row.append(&insp_shape_caption);

        let shape_linked = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .css_classes(["linked"])
            .build();
        let mut insp_shape_buttons: Vec<(String, gtk4::ToggleButton)> = Vec::new();
        let shapes = [
            ("box", "▭", "box"),
            ("ellipse", "◯", "ellipse"),
            ("diamond", "◇", "diamond"),
            ("cylinder", "⌸", "cylinder"),
        ];
        let mut first_shape_btn: Option<gtk4::ToggleButton> = None;
        for (shape_id, glyph, tip) in shapes {
            let tb = gtk4::ToggleButton::builder()
                .label(glyph)
                .tooltip_text(tip)
                .build();
            if let Some(ref g) = first_shape_btn {
                tb.set_group(Some(g));
            } else {
                tb.set_active(true);
                first_shape_btn = Some(tb.clone());
            }
            shape_linked.append(&tb);
            insp_shape_buttons.push((shape_id.to_string(), tb));
        }
        insp_shape_row.append(&shape_linked);
        insp_box.append(&insp_shape_row);

        // Adwaita Fill Swatches + Custom Color Picker
        let insp_fill_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(5)
            .build();
        let insp_fill_caption = gtk4::Label::builder()
            .label(t("Fill Color"))
            .css_classes(["caption", "dim-label"])
            .build();
        insp_fill_row.append(&insp_fill_caption);

        let btn_fill_clear = gtk4::Button::builder()
            .label("∅")
            .css_classes(["nokta-swatch"])
            .tooltip_text(t("Transparent"))
            .build();
        insp_fill_row.append(&btn_fill_clear);

        let mut fill_swatch_btns: Vec<(String, String, gtk4::Button)> = Vec::new();
        for (css_cls, fill_hex, font_hex) in ADWAITA_FILL_SWATCHES {
            let b = gtk4::Button::builder()
                .css_classes(["nokta-swatch", css_cls])
                .tooltip_text(*fill_hex)
                .build();
            insp_fill_row.append(&b);
            fill_swatch_btns.push(((*fill_hex).to_string(), (*font_hex).to_string(), b));
        }
        let fill_color_dialog = gtk4::ColorDialog::builder().with_alpha(false).build();
        let fill_color_btn = gtk4::ColorDialogButton::new(Some(fill_color_dialog));
        fill_color_btn.set_tooltip_text(Some(&t("Custom Color")));
        insp_fill_row.append(&fill_color_btn);
        insp_box.append(&insp_fill_row);

        // Style row
        let insp_style_row = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .build();
        let insp_style_caption = gtk4::Label::builder()
            .label(t("Style"))
            .css_classes(["caption", "dim-label"])
            .build();
        let insp_style_dropdown =
            gtk4::DropDown::from_strings(&["solid", "rounded", "dashed", "filled"]);
        insp_style_dropdown.set_hexpand(true);
        insp_style_row.append(&insp_style_caption);
        insp_style_row.append(&insp_style_dropdown);
        insp_box.append(&insp_style_row);

        // GNOME HIG / HCI Action Bar: Delete separated on the left | Cancel & OK on the right
        let insp_sep = gtk4::Separator::new(gtk4::Orientation::Horizontal);
        insp_sep.set_margin_top(2);
        insp_box.append(&insp_sep);

        let insp_actions = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .margin_top(2)
            .build();
        let insp_delete_content = adw::ButtonContent::builder()
            .icon_name("user-trash-symbolic")
            .label(t("Delete"))
            .build();
        let insp_delete_btn = gtk4::Button::builder()
            .child(&insp_delete_content)
            .tooltip_text(t("Delete"))
            .css_classes(["flat", "destructive-action"])
            .build();
        let insp_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        insp_spacer.set_hexpand(true);
        insp_spacer.set_width_request(16);
        let insp_cancel_btn = gtk4::Button::builder()
            .label(t("Cancel"))
            .tooltip_text("Esc")
            .build();
        let insp_ok_btn = gtk4::Button::builder()
            .label(t("OK"))
            .tooltip_text("Enter")
            .css_classes(["suggested-action"])
            .build();
        insp_actions.append(&insp_delete_btn);
        insp_actions.append(&insp_spacer);
        insp_actions.append(&insp_cancel_btn);
        insp_actions.append(&insp_ok_btn);
        insp_box.append(&insp_actions);

        inspector.set_child(Some(&insp_box));

        let canvas = Self {
            root: grid,
            drawing_area,
            hadj,
            vadj,
            hscrollbar,
            vscrollbar,
            resize_pending: Rc::new(Cell::new(false)),
            last_viewport: Rc::new(Cell::new((0.0, 0.0))),
            state,
            action_cb,
            btn_select,
            btn_add_node,
            btn_connect,
            btn_style,
            btn_zoom_in,
            btn_zoom_out,
            btn_zoom_fit,
            zoom_label,
            status_pill,
            hint_pill,
            style_popover,
            style_title_label,
            graph_type_label,
            graph_type_dropdown,
            btn_add_subgraph,
            add_subgraph_content,
            bg_label,
            font_label,
            size_label,
            font_dropdown,
            font_size_spin,
            layout_routing_label,
            splines_label,
            splines_dropdown,
            overlap_label,
            overlap_dropdown,
            neato_mode_label,
            neato_mode_dropdown,
            suppress_style_signals,
            inspector,
            insp_badge,
            insp_label_entry,
            insp_shape_row,
            insp_fill_row,
            insp_style_dropdown,
            insp_shape_buttons,
            insp_fill_val: Rc::new(RefCell::new((String::new(), String::new()))),
            insp_shape_val: Rc::new(RefCell::new("box".to_string())),
            suppress_insp_signals: Rc::new(Cell::new(false)),
            insp_resolved: Rc::new(Cell::new(true)),
            insp_label_caption,
            insp_shape_caption,
            insp_fill_caption,
            insp_style_caption,
            insp_delete_btn,
            insp_delete_content,
            insp_cancel_btn,
            insp_ok_btn,
        };

        canvas.wire_draw();
        canvas.wire_gestures();
        canvas.wire_rail_controls(&btn_bg_transparent, &bg_swatch_buttons, &bg_color_btn);
        canvas.wire_inspector_controls(&btn_fill_clear, &fill_swatch_btns, &fill_color_btn);
        canvas
    }

    pub fn connect_action<F: Fn(CanvasAction) + 'static>(&self, f: F) {
        *self.action_cb.borrow_mut() = Some(Box::new(f));
    }

    fn emit(&self, action: CanvasAction) {
        if let Some(ref cb) = *self.action_cb.borrow() {
            cb(action);
        }
    }

    /// Marks that the next rendered SVG should auto-fit if larger than the viewport.
    pub fn request_auto_fit(&self) {
        self.state.borrow_mut().auto_fit_next = true;
    }

    /// Schedules a viewport & scrollbar reconciliation (e.g. after view-mode changes).
    pub fn request_reconcile(&self) {
        self.schedule_reconcile();
    }

    fn viewport_size(&self) -> (f64, f64) {
        let dw = self.drawing_area.width() as f64;
        let dh = self.drawing_area.height() as f64;
        if dw > 1.0 && dh > 1.0 {
            self.last_viewport.set((dw, dh));
            (dw, dh)
        } else {
            let (lw, lh) = self.last_viewport.get();
            (lw.max(1.0), lh.max(1.0))
        }
    }

    /// Synchronizes horizontal and vertical Adjustments + Scrollbar visibility
    /// to the exact scaled full dimensions of the SVG plus breathing margins.
    fn sync_adjustments(&self) {
        let (vw, vh) = self.viewport_size();
        self.sync_adjustments_for_size(vw, vh);
    }

    fn sync_adjustments_for_size(&self, vw: f64, vh: f64) {
        let vw = vw.max(1.0);
        let vh = vh.max(1.0);
        let (upper_h, upper_v, max_h, max_v) = {
            let st = self.state.borrow();
            if let Some(ref svg) = st.svg {
                virtual_scroll_bounds(svg.width, svg.height, st.zoom, vw, vh)
            } else {
                (vw, vh, 0.0, 0.0)
            }
        };

        let cur_h = self.hadj.value().clamp(0.0, max_h);
        let cur_v = self.vadj.value().clamp(0.0, max_v);

        self.hadj
            .configure(cur_h, 0.0, upper_h, 48.0, (vw * 0.85).max(48.0), vw);
        self.vadj
            .configure(cur_v, 0.0, upper_v, 48.0, (vh * 0.85).max(48.0), vh);

        self.hscrollbar.set_visible(max_h > 0.5);
        self.vscrollbar.set_visible(max_v > 0.5);
    }

    fn schedule_reconcile(&self) {
        if !self.resize_pending.replace(true) {
            let c = self.clone();
            gtk4::glib::idle_add_local_full(gtk4::glib::Priority::HIGH_IDLE, move || {
                c.resize_pending.set(false);
                c.reconcile_viewport();
                gtk4::glib::ControlFlow::Break
            });
        }
    }

    fn reconcile_viewport(&self) {
        let (vw, vh) = self.viewport_size();
        let pending_fit = {
            let mut st = self.state.borrow_mut();
            if st.auto_fit_next && st.svg.is_some() && vw > 80.0 && vh > 80.0 {
                st.auto_fit_next = false;
                st.svg.as_ref().map(|s| (s.width, s.height))
            } else {
                None
            }
        };
        if let Some((doc_w, doc_h)) = pending_fit {
            if doc_w > vw - CANVAS_PAD_X * 2.0 || doc_h > vh - CANVAS_PAD_Y * 2.0 {
                self.fit_to_view();
            } else {
                self.reset_zoom();
            }
        } else {
            self.sync_adjustments_for_size(vw, vh);
            self.drawing_area.queue_draw();
        }
    }

    fn pan_by(&self, dx: f64, dy: f64) {
        let max_h = (self.hadj.upper() - self.hadj.page_size()).max(0.0);
        let max_v = (self.vadj.upper() - self.vadj.page_size()).max(0.0);
        if dx.abs() > 0.0 && max_h > 0.0 {
            self.hadj
                .set_value((self.hadj.value() + dx).clamp(0.0, max_h));
        }
        if dy.abs() > 0.0 && max_v > 0.0 {
            self.vadj
                .set_value((self.vadj.value() + dy).clamp(0.0, max_v));
        }
        self.drawing_area.queue_draw();
    }

    pub fn set_svg(&self, doc: SvgDocument, parsed: ParsedDot, elapsed_ms: u64) {
        let (vw, vh) = self.viewport_size();
        let (doc_w, doc_h, should_auto_fit) = {
            let mut st = self.state.borrow_mut();
            let prev_dims = st.svg.as_ref().map(|s| (s.width, s.height));
            let prev_zoom = st.zoom;
            let dw = doc.width;
            let dh = doc.height;
            st.graph_style = parsed.graph_style.clone();
            st.svg = Some(doc);
            st.parsed = parsed;
            st.dimmed = false;

            // Also auto-fit once when pasting a huge diagram over a small diagram that fit at ~100%
            let jumped_to_huge = if let Some((pw, ph)) = prev_dims {
                (prev_zoom - 1.0).abs() < 0.05
                    && vw > 80.0
                    && vh > 80.0
                    && pw <= vw
                    && ph <= vh
                    && (dw > vw - CANVAS_PAD_X * 2.0 || dh > vh - CANVAS_PAD_Y * 2.0)
                    && (dw > pw * 1.8 || dh > ph * 1.8)
            } else {
                false
            };

            let fit_req = st.auto_fit_next || jumped_to_huge;
            if fit_req && vw > 80.0 && vh > 80.0 {
                st.auto_fit_next = false;
            } else if fit_req {
                // Keep auto_fit_next pending until first real resize/draw!
                st.auto_fit_next = true;
            }
            (dw, dh, fit_req)
        };

        self.zoom_label
            .set_tooltip_text(Some(&format!("{:.0} × {:.0} px", doc_w, doc_h)));
        self.sync_global_style_controls();
        self.status_pill
            .set_label(&tf("Synced ({ms} ms)", &[("ms", &elapsed_ms.to_string())]));

        if should_auto_fit && vw > 80.0 && vh > 80.0 {
            if doc_w > vw - CANVAS_PAD_X * 2.0 || doc_h > vh - CANVAS_PAD_Y * 2.0 {
                self.fit_to_view();
            } else {
                self.reset_zoom();
            }
        } else if should_auto_fit {
            // Viewport not allocated yet; defer until resize/draw gives real dimensions
            self.schedule_reconcile();
            self.drawing_area.queue_draw();
        } else {
            self.sync_adjustments_for_size(vw, vh);
            self.drawing_area.queue_draw();
        }
    }

    pub fn set_typing_status(&self, debounce_ms: u32) {
        self.status_pill.set_label(&tf(
            "Typing… ({ms} ms debounce)",
            &[("ms", &debounce_ms.to_string())],
        ));
    }

    pub fn set_dimmed(&self, dimmed: bool) {
        self.state.borrow_mut().dimmed = dimmed;
        self.drawing_area.queue_draw();
    }

    pub fn set_active_cluster(&self, cluster: Option<String>) {
        let changed = {
            let mut st = self.state.borrow_mut();
            if st.active_cluster != cluster {
                st.active_cluster = cluster;
                true
            } else {
                false
            }
        };
        if changed {
            self.drawing_area.queue_draw();
        }
    }

    pub fn set_tool(&self, tool: CanvasTool) {
        {
            let mut st = self.state.borrow_mut();
            st.tool = tool;
            if tool != CanvasTool::ConnectEdge {
                st.connect_source = None;
            }
        }
        match tool {
            CanvasTool::Select => self.btn_select.set_active(true),
            CanvasTool::AddNode => self.btn_add_node.set_active(true),
            CanvasTool::ConnectEdge => self.btn_connect.set_active(true),
        }
        self.update_hint();
        self.drawing_area.queue_draw();
    }

    pub fn zoom_in(&self) {
        let next = self.state.borrow().zoom * 1.2;
        self.set_zoom_around(next, None);
    }

    pub fn zoom_out(&self) {
        let next = self.state.borrow().zoom / 1.2;
        self.set_zoom_around(next, None);
    }

    pub fn reset_zoom(&self) {
        self.state.borrow_mut().zoom = 1.0;
        self.zoom_label.set_label("100%");
        self.sync_adjustments();
        self.center_scrollbars();
        self.drawing_area.queue_draw();
    }

    pub fn fit_to_view(&self) {
        let (vw, vh) = self.viewport_size();
        let fit = {
            let st = self.state.borrow();
            if let Some(ref svg) = st.svg
                && vw > 60.0
                && vh > 60.0
            {
                compute_fit_zoom(svg.width, svg.height, vw, vh)
            } else {
                1.0
            }
        };
        self.state.borrow_mut().zoom = fit;
        self.zoom_label
            .set_label(&format!("{}%", (fit * 100.0).round().max(1.0) as i32));
        self.sync_adjustments_for_size(vw, vh);
        self.center_scrollbars();
        self.drawing_area.queue_draw();
    }

    fn center_scrollbars(&self) {
        let max_h = (self.hadj.upper() - self.hadj.page_size()).max(0.0);
        let max_v = (self.vadj.upper() - self.vadj.page_size()).max(0.0);
        self.hadj.set_value(max_h / 2.0);
        self.vadj.set_value(max_v / 2.0);
        self.drawing_area.queue_draw();
    }

    fn set_zoom_around(&self, z: f64, focus_view: Option<(f64, f64)>) {
        let clamped = z.clamp(MIN_ZOOM, MAX_ZOOM);
        let old_zoom = self.state.borrow().zoom;
        if (clamped - old_zoom).abs() < 1e-6 {
            return;
        }

        let (vw, vh) = self.viewport_size();
        let (fx, fy) = focus_view.unwrap_or((vw / 2.0, vh / 2.0));

        // Anchor the exact SVG point under (fx, fy)
        let (svg_x, svg_y) = self.screen_to_svg(fx, fy);

        self.state.borrow_mut().zoom = clamped;
        self.zoom_label
            .set_label(&format!("{}%", (clamped * 100.0).round().max(1.0) as i32));
        self.sync_adjustments_for_size(vw, vh);

        // Compute new scroll position so (svg_x, svg_y) remains directly under (fx, fy)
        let max_h = (self.hadj.upper() - self.hadj.page_size()).max(0.0);
        let max_v = (self.vadj.upper() - self.vadj.page_size()).max(0.0);
        if max_h > 0.0 {
            let new_h = (CANVAS_PAD_X + svg_x * clamped - fx).clamp(0.0, max_h);
            self.hadj.set_value(new_h);
        }
        if max_v > 0.0 {
            let new_v = (CANVAS_PAD_Y + svg_y * clamped - fy).clamp(0.0, max_v);
            self.vadj.set_value(new_v);
        }
        self.drawing_area.queue_draw();
    }

    fn compute_transform(&self, area_w: f64, area_h: f64) -> (f64, f64, f64) {
        let (doc_w, doc_h, scale) = {
            let st = self.state.borrow();
            let (dw, dh) = st
                .svg
                .as_ref()
                .map(|s| (s.width, s.height))
                .unwrap_or((480.0, 320.0));
            (dw, dh, st.zoom)
        };
        let (ox, oy) = virtual_viewport_origin(
            doc_w,
            doc_h,
            scale,
            area_w,
            area_h,
            self.hadj.value(),
            self.vadj.value(),
        );
        (ox, oy, scale)
    }

    fn screen_to_svg(&self, sx: f64, sy: f64) -> (f64, f64) {
        let (w, h) = self.viewport_size();
        let (ox, oy, scale) = self.compute_transform(w, h);
        ((sx - ox) / scale, (sy - oy) / scale)
    }

    fn svg_to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        let (w, h) = self.viewport_size();
        let (ox, oy, scale) = self.compute_transform(w, h);
        (ox + x * scale, oy + y * scale)
    }

    fn wire_draw(&self) {
        {
            let canvas = self.clone();
            self.drawing_area.set_draw_func(move |_da, cr, w, h| {
                canvas.draw_canvas(cr, w as f64, h as f64);
            });
        }
        {
            // Defer scrollbar visibility/adjustment sync out of GTK size_allocate at HIGH_IDLE priority
            let canvas = self.clone();
            self.drawing_area.connect_resize(move |_da, w, h| {
                if w > 1 && h > 1 {
                    canvas.last_viewport.set((w as f64, h as f64));
                }
                canvas.schedule_reconcile();
            });
        }
        {
            let da = self.drawing_area.clone();
            self.hadj.connect_value_changed(move |_| {
                da.queue_draw();
            });
        }
        {
            let da = self.drawing_area.clone();
            self.vadj.connect_value_changed(move |_| {
                da.queue_draw();
            });
        }
    }

    fn draw_canvas(&self, cr: &cairo::Context, area_w: f64, area_h: f64) {
        if area_w > 1.0 && area_h > 1.0 {
            self.last_viewport.set((area_w, area_h));
        }

        // Subtle dot-grid paper background matching GNOME theme
        let is_dark = adw::StyleManager::default().is_dark();
        if is_dark {
            cr.set_source_rgb(0.14, 0.14, 0.16);
        } else {
            cr.set_source_rgb(0.95, 0.95, 0.96);
        }
        let _ = cr.paint();

        // Clipped alignment dot grid (only draws visible viewport region for 60fps on huge graphs)
        if is_dark {
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.06);
        } else {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.07);
        }
        let step = 22.0;
        let (cx1, cy1, cx2, cy2) = cr
            .clip_extents()
            .unwrap_or((0.0, 0.0, area_w, area_h));
        let start_x = ((cx1 / step).floor() * step).max(step);
        let start_y = ((cy1 / step).floor() * step).max(step);
        let end_x = cx2.min(area_w);
        let end_y = cy2.min(area_h);
        let mut gx = start_x;
        while gx < end_x {
            let mut gy = start_y;
            while gy < end_y {
                cr.arc(gx, gy, 1.0, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                gy += step;
            }
            gx += step;
        }

        // Verify scrollbar adjustments & pending auto-fit always match the live SVG + viewport size
        let needs_reconcile = {
            let st = self.state.borrow();
            if let Some(ref svg) = st.svg {
                let (exp_uh, exp_uv, _, _) =
                    virtual_scroll_bounds(svg.width, svg.height, st.zoom, area_w, area_h);
                (st.auto_fit_next && area_w > 80.0 && area_h > 80.0)
                    || (self.hadj.page_size() - area_w).abs() > 1.0
                    || (self.vadj.page_size() - area_h).abs() > 1.0
                    || (self.hadj.upper() - exp_uh).abs() > 1.0
                    || (self.vadj.upper() - exp_uv).abs() > 1.0
            } else {
                false
            }
        };
        if needs_reconcile {
            self.schedule_reconcile();
        }

        let (ox, oy, scale) = self.compute_transform(area_w, area_h);
        let st = self.state.borrow();
        let Some(ref svg) = st.svg else {
            return;
        };

        let _ = cr.save();
        // Clip strictly to visible viewport so push_group / librsvg never allocate full-SVG surfaces
        cr.rectangle(0.0, 0.0, area_w, area_h);
        cr.clip();
        cr.translate(ox, oy);
        cr.scale(scale, scale);

        // Subtle card shadow under diagram page
        cr.set_source_rgba(0.0, 0.0, 0.0, if is_dark { 0.35 } else { 0.10 });
        cr.rectangle(3.0, 4.0, svg.width, svg.height);
        let _ = cr.fill();

        // Render SVG document via librsvg
        let viewport = rsvg::Rectangle::new(0.0, 0.0, svg.width, svg.height);
        if st.dimmed {
            cr.push_group();
            let _ = svg.handle.render_document(cr, &viewport);
            cr.pop_group_to_source().ok();
            let _ = cr.paint_with_alpha(0.55);
        } else {
            let _ = svg.handle.render_document(cr, &viewport);
        }

        // Bidirectional Scope Highlight: highlight active subgraph cluster from text cursor!
        if let Some(ref cl_id) = st.active_cluster
            && let Some(cl) = svg.find_cluster(cl_id)
        {
            cr.set_source_rgba(0.21, 0.52, 0.89, 0.9);
            cr.set_line_width(2.0 / scale.sqrt());
            cr.set_dash(&[6.0, 4.0], 0.0);
            cr.rectangle(
                cl.rect.x - 3.0,
                cl.rect.y - 3.0,
                cl.rect.width + 6.0,
                cl.rect.height + 6.0,
            );
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }

        // Selected node / edge highlight ring + Modeless '+' connection ports on nodes
        for el in &svg.elements {
            let is_selected = match (&st.selected, el.kind) {
                (Some(SelectedItem::Node(id)), ElementKind::Node) => &el.title == id,
                (Some(SelectedItem::Edge { from, to }), ElementKind::Edge) => {
                    el.from.as_deref() == Some(from.as_str())
                        && el.to.as_deref() == Some(to.as_str())
                }
                _ => false,
            };
            let is_conn_src = el.kind == ElementKind::Node
                && st.connect_source.as_deref() == Some(el.title.as_str());
            let is_hovered = el.kind == ElementKind::Node
                && st.hovered_node.as_deref() == Some(el.title.as_str());

            if is_selected || is_conn_src {
                cr.set_source_rgba(0.21, 0.52, 0.89, 0.95);
                cr.set_line_width(2.4 / scale.sqrt());
                cr.rectangle(
                    el.rect.x - 4.0,
                    el.rect.y - 4.0,
                    el.rect.width + 8.0,
                    el.rect.height + 8.0,
                );
                let _ = cr.stroke();
            } else if is_hovered {
                cr.set_source_rgba(0.21, 0.52, 0.89, 0.45);
                cr.set_line_width(1.6 / scale.sqrt());
                cr.rectangle(
                    el.rect.x - 3.0,
                    el.rect.y - 3.0,
                    el.rect.width + 6.0,
                    el.rect.height + 6.0,
                );
                let _ = cr.stroke();
            }

            // Draw modeless '+' quick-connect port handle ONLY on hover or active connection source
            if el.kind == ElementKind::Node && (is_hovered || is_conn_src) {
                let (px, py) = el.rect.port_center();
                let r = 6.5;
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.arc(px, py, r, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();

                cr.set_source_rgba(0.21, 0.52, 0.89, 0.95);
                cr.set_line_width(1.5);
                cr.arc(px, py, r, 0.0, std::f64::consts::TAU);
                let _ = cr.stroke();

                // Plus sign inside port
                cr.move_to(px - 3.0, py);
                cr.line_to(px + 3.0, py);
                cr.move_to(px, py - 3.0);
                cr.line_to(px, py + 3.0);
                let _ = cr.stroke();
            }
        }

        // Rubber-band dashed connector line from source node to cursor
        if let Some(ref src_id) = st.connect_source
            && let Some(src_el) = svg.find_node(src_id)
            && let Some((mx, my)) = st.pointer_svg
        {
            let (sx, sy) = src_el.rect.port_center();
            cr.set_source_rgba(0.21, 0.52, 0.89, 0.9);
            cr.set_line_width(2.0);
            cr.set_dash(&[5.0, 4.0], 0.0);
            cr.move_to(sx, sy);
            cr.line_to(mx, my);
            let _ = cr.stroke();
            cr.set_dash(&[], 0.0);
        }

        let _ = cr.restore();
    }

    fn wire_gestures(&self) {
        // Click gesture: focuses canvas for keyboard arrows + Select / Inspect / Add Node / Connect Edge
        let click = gtk4::GestureClick::new();
        click.set_button(1);
        {
            let canvas = self.clone();
            click.connect_released(move |_g, _n, x, y| {
                canvas.drawing_area.grab_focus();
                canvas.handle_click(x, y);
            });
        }
        self.drawing_area.add_controller(click);

        // Motion tracker on drawing_area for hover-only '+' ports, pointer_view, and rubber-band edge
        let motion = gtk4::EventControllerMotion::new();
        {
            let canvas = self.clone();
            motion.connect_motion(move |_m, x, y| {
                let (sx, sy) = canvas.screen_to_svg(x, y);
                let needs_redraw = {
                    let mut st = canvas.state.borrow_mut();
                    st.pointer_view = Some((x, y));
                    let next_hover = st
                        .svg
                        .as_ref()
                        .and_then(|svg| svg.hovered_node_at(sx, sy, 11.0));
                    let hover_changed = st.hovered_node != next_hover;
                    if hover_changed {
                        st.hovered_node = next_hover;
                    }
                    let has_source = st.connect_source.is_some();
                    if has_source {
                        st.pointer_svg = Some((sx, sy));
                    }
                    hover_changed || has_source
                };
                if needs_redraw {
                    canvas.drawing_area.queue_draw();
                }
            });
        }
        {
            let canvas = self.clone();
            motion.connect_leave(move |_m| {
                let needs_redraw = {
                    let mut st = canvas.state.borrow_mut();
                    st.pointer_view = None;
                    let had_hover = st.hovered_node.take().is_some();
                    let had_ptr = st.pointer_svg.take().is_some();
                    had_hover || had_ptr
                };
                if needs_redraw {
                    canvas.drawing_area.queue_draw();
                }
            });
        }
        self.drawing_area.add_controller(motion);

        // Grab-to-pan gesture (middle button anywhere; left button anywhere except '+' connect ports)
        let drag = gtk4::GestureDrag::new();
        drag.set_button(0);
        {
            let canvas = self.clone();
            drag.connect_drag_begin(move |d, vx, vy| {
                let btn = d.current_button();
                if btn != 1 && btn != 2 {
                    return;
                }
                canvas.drawing_area.grab_focus();
                let start_h = canvas.hadj.value();
                let start_v = canvas.vadj.value();
                let can_pan = if btn == 2 {
                    true
                } else {
                    let (sx, sy) = canvas.screen_to_svg(vx, vy);
                    let st = canvas.state.borrow();
                    let on_connect_port = matches!(
                        st.svg.as_ref().and_then(|svg| svg.hit_test(sx, sy, 10.0)),
                        Some(HitResult::NodePort(_))
                    );
                    st.tool == CanvasTool::Select && st.connect_source.is_none() && !on_connect_port
                };
                let mut st = canvas.state.borrow_mut();
                st.pan_active = can_pan;
                st.did_pan = false;
                st.drag_start_scroll = (start_h, start_v);
            });
        }
        {
            let canvas = self.clone();
            drag.connect_drag_update(move |_d, ox, oy| {
                let (active, start_h, start_v) = {
                    let mut st = canvas.state.borrow_mut();
                    if !st.pan_active {
                        return;
                    }
                    if !st.did_pan && (ox.abs() > 5.0 || oy.abs() > 5.0) {
                        st.did_pan = true;
                    }
                    (st.did_pan, st.drag_start_scroll.0, st.drag_start_scroll.1)
                };
                if active {
                    canvas.drawing_area.set_cursor_from_name(Some("grabbing"));
                    let max_h = (canvas.hadj.upper() - canvas.hadj.page_size()).max(0.0);
                    let max_v = (canvas.vadj.upper() - canvas.vadj.page_size()).max(0.0);
                    if max_h > 0.0 {
                        canvas.hadj.set_value((start_h - ox).clamp(0.0, max_h));
                    }
                    if max_v > 0.0 {
                        canvas.vadj.set_value((start_v - oy).clamp(0.0, max_v));
                    }
                }
            });
        }
        {
            let canvas = self.clone();
            drag.connect_drag_end(move |_d, _ox, _oy| {
                canvas.state.borrow_mut().pan_active = false;
                canvas.drawing_area.set_cursor(None);
            });
        }
        self.drawing_area.add_controller(drag);

        // Scroll: Ctrl+Scroll zooms around cursor; Shift+Scroll pans horizontally; Scroll pans both axes
        let scroll = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
        {
            let canvas = self.clone();
            scroll.connect_scroll(move |s, dx, dy| {
                let mods = s.current_event_state();
                if mods.contains(gdk::ModifierType::CONTROL_MASK) {
                    let (cur_zoom, focus) = {
                        let st = canvas.state.borrow();
                        (st.zoom, st.pointer_view)
                    };
                    let delta = if dy.abs() > 0.0 { dy } else { dx };
                    let factor = if delta < 0.0 { 1.18 } else { 1.0 / 1.18 };
                    canvas.set_zoom_around(cur_zoom * factor, focus);
                } else if mods.contains(gdk::ModifierType::SHIFT_MASK) && dx.abs() < 0.001 {
                    canvas.pan_by(dy * 56.0, 0.0);
                } else {
                    canvas.pan_by(dx * 56.0, dy * 56.0);
                }
                gtk4::glib::Propagation::Stop
            });
        }
        self.drawing_area.add_controller(scroll);

        // Native Wayland / Touchpad Pinch-to-Zoom
        let pinch = gtk4::GestureZoom::new();
        {
            let canvas = self.clone();
            pinch.connect_begin(move |_g, _seq| {
                let z = canvas.state.borrow().zoom;
                canvas.state.borrow_mut().pinch_start_zoom = z;
            });
        }
        {
            let canvas = self.clone();
            pinch.connect_scale_changed(move |_g, scale| {
                let (base, focus) = {
                    let st = canvas.state.borrow();
                    (st.pinch_start_zoom, st.pointer_view)
                };
                canvas.set_zoom_around(base * scale, focus);
            });
        }
        self.drawing_area.add_controller(pinch);

        // GNOME HCI Keyboard Navigation when preview canvas is focused:
        // Arrows (Shift=fast), PageUp/Down, Home, F (fit), +/-/0 (zoom), V/N/E (tools), Escape
        let keys = gtk4::EventControllerKey::new();
        {
            let canvas = self.clone();
            keys.connect_key_pressed(move |_ctrl, key, _code, mods| {
                // Never intercept Ctrl/Alt/Super window or desktop shortcuts (e.g. Ctrl+N, Ctrl+S, Ctrl+Plus)
                if mods.intersects(
                    gdk::ModifierType::CONTROL_MASK
                        | gdk::ModifierType::ALT_MASK
                        | gdk::ModifierType::SUPER_MASK
                        | gdk::ModifierType::META_MASK,
                ) {
                    return gtk4::glib::Propagation::Proceed;
                }
                let shift = mods.contains(gdk::ModifierType::SHIFT_MASK);
                let step = if shift { 200.0 } else { 64.0 };
                let vw = canvas.drawing_area.width().max(1) as f64;
                let vh = canvas.drawing_area.height().max(1) as f64;

                match key {
                    gdk::Key::Left | gdk::Key::KP_Left => {
                        canvas.pan_by(-step, 0.0);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Right | gdk::Key::KP_Right => {
                        canvas.pan_by(step, 0.0);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Up | gdk::Key::KP_Up => {
                        canvas.pan_by(0.0, -step);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Down | gdk::Key::KP_Down => {
                        canvas.pan_by(0.0, step);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Page_Up | gdk::Key::KP_Page_Up => {
                        if shift {
                            canvas.pan_by(-vw * 0.8, 0.0);
                        } else {
                            canvas.pan_by(0.0, -vh * 0.8);
                        }
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Page_Down | gdk::Key::KP_Page_Down => {
                        if shift {
                            canvas.pan_by(vw * 0.8, 0.0);
                        } else {
                            canvas.pan_by(0.0, vh * 0.8);
                        }
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Home | gdk::Key::KP_Home => {
                        canvas.center_scrollbars();
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::f | gdk::Key::F => {
                        canvas.fit_to_view();
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => {
                        canvas.zoom_in();
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::minus | gdk::Key::KP_Subtract => {
                        canvas.zoom_out();
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::_0 | gdk::Key::KP_0 => {
                        canvas.reset_zoom();
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::v | gdk::Key::V => {
                        canvas.set_tool(CanvasTool::Select);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::n | gdk::Key::N => {
                        canvas.set_tool(CanvasTool::AddNode);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::e | gdk::Key::E => {
                        canvas.set_tool(CanvasTool::ConnectEdge);
                        gtk4::glib::Propagation::Stop
                    }
                    gdk::Key::Escape => {
                        {
                            let mut st = canvas.state.borrow_mut();
                            st.connect_source = None;
                            st.selected = None;
                        }
                        canvas.inspector.popdown();
                        canvas.update_hint();
                        canvas.drawing_area.queue_draw();
                        gtk4::glib::Propagation::Stop
                    }
                    _ => gtk4::glib::Propagation::Proceed,
                }
            });
        }
        self.drawing_area.add_controller(keys);
    }

    fn handle_click(&self, screen_x: f64, screen_y: f64) {
        {
            let mut st = self.state.borrow_mut();
            if st.did_pan {
                st.did_pan = false;
                return;
            }
        }
        let (sx, sy) = self.screen_to_svg(screen_x, screen_y);
        let (tool, connect_src, hit) = {
            let st = self.state.borrow();
            let hit = st.svg.as_ref().and_then(|svg| svg.hit_test(sx, sy, 10.0));
            (st.tool, st.connect_source.clone(), hit)
        };

        // 1. Modeless '+' quick-connect port clicked
        if let Some(HitResult::NodePort(node_id)) = hit {
            self.inspector.popdown();
            self.state.borrow_mut().connect_source = Some(node_id);
            self.update_hint();
            self.drawing_area.queue_draw();
            return;
        }

        // 2. Completing an active edge connection
        if let Some(src_id) = connect_src {
            if let Some(HitResult::Element(el)) = hit
                && el.kind == ElementKind::Node
            {
                self.state.borrow_mut().connect_source = None;
                self.emit(CanvasAction::ConnectEdge {
                    from: src_id,
                    to: el.title,
                });
                if tool == CanvasTool::ConnectEdge {
                    self.set_tool(CanvasTool::Select);
                } else {
                    self.update_hint();
                    self.drawing_area.queue_draw();
                }
            } else {
                self.state.borrow_mut().connect_source = None;
                self.update_hint();
                self.drawing_area.queue_draw();
            }
            return;
        }

        // 3. Add Node tool
        if tool == CanvasTool::AddNode {
            self.inspector.popdown();
            self.emit(CanvasAction::AddNode);
            self.set_tool(CanvasTool::Select);
            return;
        }

        // 4. Connect Edge tool (selecting source node)
        if tool == CanvasTool::ConnectEdge {
            if let Some(HitResult::Element(el)) = hit
                && el.kind == ElementKind::Node
            {
                self.state.borrow_mut().connect_source = Some(el.title);
                self.update_hint();
                self.drawing_area.queue_draw();
            }
            return;
        }

        // 5. Select / Inspect mode
        if let Some(HitResult::Element(el)) = hit {
            let (ax, ay) = self.svg_to_screen(el.rect.x + el.rect.width / 2.0, el.rect.y);
            match el.kind {
                ElementKind::Node => {
                    let node_info = self.state.borrow().parsed.find_node(&el.title).cloned();
                    self.state.borrow_mut().selected = Some(SelectedItem::Node(el.title.clone()));
                    if let Some(ref n) = node_info {
                        self.emit(CanvasAction::SelectElementLine(n.line));
                    }
                    self.open_node_inspector(&el.title, node_info.as_ref(), ax, ay);
                }
                ElementKind::Edge => {
                    if let (Some(from), Some(to)) = (el.from, el.to) {
                        let edge_info = self.state.borrow().parsed.find_edge(&from, &to).cloned();
                        self.state.borrow_mut().selected = Some(SelectedItem::Edge {
                            from: from.clone(),
                            to: to.clone(),
                        });
                        if let Some(ref e) = edge_info {
                            self.emit(CanvasAction::SelectElementLine(e.line));
                        }
                        self.open_edge_inspector(&from, &to, edge_info.as_ref(), ax, ay);
                    }
                }
                ElementKind::Cluster => {}
            }
            self.drawing_area.queue_draw();
        } else {
            self.state.borrow_mut().selected = None;
            self.inspector.popdown();
            self.drawing_area.queue_draw();
        }
    }

    fn open_node_inspector(&self, id: &str, node: Option<&DotNode>, ax: f64, ay: f64) {
        if !self.insp_resolved.replace(true) {
            self.emit(CanvasAction::InspectorCancel);
        }

        self.suppress_insp_signals.set(true);
        self.insp_badge.set_label(&format!("node: {id}"));
        let label = node.map(|n| n.label.as_str()).unwrap_or(id);
        let shape = node.map(|n| n.shape.as_str()).unwrap_or("box");
        let style = node.map(|n| n.style.as_str()).unwrap_or("solid");
        let fill = node.map(|n| n.fillcolor.as_str()).unwrap_or("");
        let fcol = node.map(|n| n.fontcolor.as_str()).unwrap_or("");

        self.insp_label_entry.set_text(label);
        self.insp_shape_row.set_visible(true);
        self.insp_fill_row.set_visible(true);
        *self.insp_shape_val.borrow_mut() = shape.to_string();
        *self.insp_fill_val.borrow_mut() = (fill.to_string(), fcol.to_string());

        for (sid, btn) in &self.insp_shape_buttons {
            if sid == shape {
                btn.set_active(true);
            }
        }

        let style_idx = if style.contains("rounded") {
            1
        } else if style.contains("dashed") {
            2
        } else if style.contains("filled") {
            3
        } else {
            0
        };
        self.insp_style_dropdown.set_selected(style_idx);
        self.suppress_insp_signals.set(false);

        self.insp_resolved.set(false);
        self.emit(CanvasAction::InspectorBegin);

        self.inspector.set_pointing_to(Some(&gdk::Rectangle::new(
            ax.round() as i32,
            ay.round() as i32,
            1,
            1,
        )));
        self.inspector.popup();
        self.insp_label_entry.grab_focus();
        self.insp_label_entry.set_position(-1);
    }

    fn open_edge_inspector(&self, from: &str, to: &str, edge: Option<&DotEdge>, ax: f64, ay: f64) {
        if !self.insp_resolved.replace(true) {
            self.emit(CanvasAction::InspectorCancel);
        }

        self.suppress_insp_signals.set(true);
        let op = edge.map(|e| e.op.as_str()).unwrap_or("->");
        self.insp_badge.set_label(&format!("{from} {op} {to}"));
        self.insp_label_entry
            .set_text(edge.map(|e| e.label.as_str()).unwrap_or(""));
        self.insp_shape_row.set_visible(false);
        self.insp_fill_row.set_visible(false);

        let style = edge.map(|e| e.style.as_str()).unwrap_or("solid");
        self.insp_style_dropdown
            .set_selected(if style.contains("dashed") { 2 } else { 0 });
        self.suppress_insp_signals.set(false);

        self.insp_resolved.set(false);
        self.emit(CanvasAction::InspectorBegin);

        self.inspector.set_pointing_to(Some(&gdk::Rectangle::new(
            ax.round() as i32,
            ay.round() as i32,
            1,
            1,
        )));
        self.inspector.popup();
        self.insp_label_entry.grab_focus();
        self.insp_label_entry.set_position(-1);
    }

    fn emit_inspector_patch(&self) {
        if self.suppress_insp_signals.get() {
            return;
        }
        let sel = self.state.borrow().selected.clone();
        let label = self.insp_label_entry.text().to_string();
        let style_idx = self.insp_style_dropdown.selected();
        let style = match style_idx {
            1 => "rounded",
            2 => "dashed",
            3 => "filled",
            _ => "solid",
        }
        .to_string();

        match sel {
            Some(SelectedItem::Node(id)) => {
                let shape = self.insp_shape_val.borrow().clone();
                let (fillcolor, fontcolor) = self.insp_fill_val.borrow().clone();
                self.emit(CanvasAction::PatchNode {
                    id,
                    label,
                    shape,
                    style,
                    fillcolor,
                    fontcolor,
                });
            }
            Some(SelectedItem::Edge { from, to }) => {
                self.emit(CanvasAction::PatchEdge {
                    from,
                    to,
                    label,
                    style,
                });
            }
            None => {}
        }
    }

    fn sync_global_style_controls(&self) {
        self.suppress_style_signals.set(true);
        let (gs, header_kind) = {
            let st = self.state.borrow();
            (st.graph_style.clone(), st.parsed.header_kind)
        };
        let cur_gt = self.graph_type_dropdown.selected();
        let keep_profile = (cur_gt == 4 && header_kind == DotHeaderKind::Digraph)
            || (cur_gt == 5 && header_kind == DotHeaderKind::StrictDigraph);
        if !keep_profile {
            self.graph_type_dropdown
                .set_selected(GraphTypeChoice::dropdown_index_for_header(header_kind));
        }
        if let Some(idx) = FONT_FAMILIES
            .iter()
            .position(|f| f.eq_ignore_ascii_case(&gs.fontname))
        {
            self.font_dropdown.set_selected(idx as u32);
        }
        self.font_size_spin.set_value(gs.fontsize as f64);
        self.splines_dropdown
            .set_selected(spline_dropdown_index(&gs.splines));
        self.overlap_dropdown
            .set_selected(overlap_dropdown_index(&gs.overlap));
        self.neato_mode_dropdown
            .set_selected(neato_mode_dropdown_index(&gs.layout_mode));
        self.suppress_style_signals.set(false);
    }

    fn emit_global_style(&self, override_bg: Option<String>) {
        if self.suppress_style_signals.get() {
            return;
        }
        let bgcolor = override_bg.unwrap_or_else(|| self.state.borrow().graph_style.bgcolor.clone());
        self.state.borrow_mut().graph_style.bgcolor = bgcolor.clone();
        let fontname = FONT_FAMILIES
            .get(self.font_dropdown.selected() as usize)
            .copied()
            .unwrap_or("Sans")
            .to_string();
        let fontsize = self.font_size_spin.value().round() as u32;
        self.emit(CanvasAction::PatchGraphStyle {
            bgcolor,
            fontname,
            fontsize,
        });
    }

    fn emit_layout_options(&self) {
        if self.suppress_style_signals.get() {
            return;
        }
        let splines = SPLINE_VALUES
            .get(self.splines_dropdown.selected() as usize)
            .copied()
            .unwrap_or("")
            .to_string();
        let overlap = OVERLAP_VALUES
            .get(self.overlap_dropdown.selected() as usize)
            .copied()
            .unwrap_or("")
            .to_string();
        let mode = NEATO_MODE_VALUES
            .get(self.neato_mode_dropdown.selected() as usize)
            .copied()
            .unwrap_or("")
            .to_string();
        {
            let mut st = self.state.borrow_mut();
            st.graph_style.splines = splines.clone();
            st.graph_style.overlap = overlap.clone();
            st.graph_style.layout_mode = mode.clone();
        }
        self.emit(CanvasAction::PatchGraphLayoutOptions {
            splines,
            overlap,
            mode,
        });
    }

    fn wire_rail_controls(
        &self,
        btn_bg_transparent: &gtk4::Button,
        bg_swatches: &[(String, gtk4::Button)],
        bg_color_btn: &gtk4::ColorDialogButton,
    ) {
        {
            let c = self.clone();
            self.btn_select.connect_toggled(move |b| {
                if b.is_active() {
                    c.state.borrow_mut().tool = CanvasTool::Select;
                    c.state.borrow_mut().connect_source = None;
                    c.update_hint();
                    c.drawing_area.queue_draw();
                }
            });
        }
        {
            let c = self.clone();
            self.btn_add_node.connect_toggled(move |b| {
                if b.is_active() {
                    c.state.borrow_mut().tool = CanvasTool::AddNode;
                    c.state.borrow_mut().connect_source = None;
                    c.update_hint();
                    c.drawing_area.queue_draw();
                }
            });
        }
        {
            let c = self.clone();
            self.btn_connect.connect_toggled(move |b| {
                if b.is_active() {
                    c.state.borrow_mut().tool = CanvasTool::ConnectEdge;
                    c.update_hint();
                    c.drawing_area.queue_draw();
                }
            });
        }

        {
            let c = self.clone();
            self.btn_zoom_in.connect_clicked(move |_| {
                c.drawing_area.grab_focus();
                c.zoom_in();
            });
        }
        {
            let c = self.clone();
            self.btn_zoom_out.connect_clicked(move |_| {
                c.drawing_area.grab_focus();
                c.zoom_out();
            });
        }
        {
            let c = self.clone();
            self.btn_zoom_fit.connect_clicked(move |_| {
                c.drawing_area.grab_focus();
                c.fit_to_view();
            });
        }

        // Graph type & subgraph insertion controls
        {
            let c = self.clone();
            self.graph_type_dropdown.connect_selected_notify(move |dd| {
                if !c.suppress_style_signals.get()
                    && let Some(choice) = GraphTypeChoice::from_dropdown_index(dd.selected())
                {
                    c.emit(CanvasAction::ChangeGraphType(choice));
                }
            });
        }
        {
            let c = self.clone();
            self.btn_add_subgraph.connect_clicked(move |_| {
                c.style_popover.popdown();
                c.emit(CanvasAction::InsertSubgraph);
            });
        }

        // Global background & font controls
        {
            let c = self.clone();
            btn_bg_transparent.connect_clicked(move |_| {
                c.emit_global_style(Some("transparent".to_string()));
            });
        }
        for (hex, btn) in bg_swatches {
            let c = self.clone();
            let hex = hex.clone();
            btn.connect_clicked(move |_| {
                c.emit_global_style(Some(hex.clone()));
            });
        }
        {
            let c = self.clone();
            bg_color_btn.connect_rgba_notify(move |btn| {
                let rgba = btn.rgba();
                c.emit_global_style(Some(rgba_to_hex(&rgba)));
            });
        }
        {
            let c = self.clone();
            self.font_dropdown.connect_selected_notify(move |_| {
                c.emit_global_style(None);
            });
        }
        {
            let c = self.clone();
            self.font_size_spin.connect_value_changed(move |_| {
                c.emit_global_style(None);
            });
        }

        // Layout & routing controls (splines, overlap / GTS, neato mode)
        {
            let c = self.clone();
            self.splines_dropdown.connect_selected_notify(move |_| {
                c.emit_layout_options();
            });
        }
        {
            let c = self.clone();
            self.overlap_dropdown.connect_selected_notify(move |_| {
                c.emit_layout_options();
            });
        }
        {
            let c = self.clone();
            self.neato_mode_dropdown.connect_selected_notify(move |_| {
                c.emit_layout_options();
            });
        }
    }

    fn wire_inspector_controls(
        &self,
        btn_fill_clear: &gtk4::Button,
        fill_swatches: &[(String, String, gtk4::Button)],
        fill_color_btn: &gtk4::ColorDialogButton,
    ) {
        {
            let c = self.clone();
            self.insp_label_entry.connect_changed(move |_| {
                c.emit_inspector_patch();
            });
        }
        {
            // Pressing Enter in the label entry confirms changes (OK)
            let c = self.clone();
            self.insp_label_entry.connect_activate(move |_| {
                c.insp_resolved.set(true);
                c.emit(CanvasAction::InspectorCommit);
                c.inspector.popdown();
            });
        }
        for (shape_id, btn) in &self.insp_shape_buttons {
            let c = self.clone();
            let sid = shape_id.clone();
            btn.connect_toggled(move |b| {
                if b.is_active() {
                    *c.insp_shape_val.borrow_mut() = sid.clone();
                    c.emit_inspector_patch();
                }
            });
        }
        {
            let c = self.clone();
            btn_fill_clear.connect_clicked(move |_| {
                *c.insp_fill_val.borrow_mut() = (String::new(), String::new());
                c.emit_inspector_patch();
            });
        }
        for (fill_hex, font_hex, btn) in fill_swatches {
            let c = self.clone();
            let fh = fill_hex.clone();
            let tch = font_hex.clone();
            btn.connect_clicked(move |_| {
                *c.insp_fill_val.borrow_mut() = (fh.clone(), tch.clone());
                c.emit_inspector_patch();
            });
        }
        {
            let c = self.clone();
            fill_color_btn.connect_rgba_notify(move |btn| {
                let rgba = btn.rgba();
                let hex = rgba_to_hex(&rgba);
                let luma = 0.299 * rgba.red() + 0.587 * rgba.green() + 0.114 * rgba.blue();
                let contrast_fg = if luma > 0.55 { "#1e293b" } else { "#ffffff" };
                *c.insp_fill_val.borrow_mut() = (hex, contrast_fg.to_string());
                c.emit_inspector_patch();
            });
        }
        {
            let c = self.clone();
            self.insp_style_dropdown.connect_selected_notify(move |_| {
                c.emit_inspector_patch();
            });
        }
        {
            let c = self.clone();
            self.insp_ok_btn.connect_clicked(move |_| {
                c.insp_resolved.set(true);
                c.emit(CanvasAction::InspectorCommit);
                c.inspector.popdown();
            });
        }
        {
            let c = self.clone();
            self.insp_cancel_btn.connect_clicked(move |_| {
                c.insp_resolved.set(true);
                c.inspector.popdown();
                c.emit(CanvasAction::InspectorCancel);
            });
        }
        {
            let c = self.clone();
            self.insp_delete_btn.connect_clicked(move |_| {
                c.insp_resolved.set(true);
                let sel = c.state.borrow_mut().selected.take();
                c.inspector.popdown();
                match sel {
                    Some(SelectedItem::Node(id)) => c.emit(CanvasAction::DeleteNode(id)),
                    Some(SelectedItem::Edge { from, to }) => {
                        c.emit(CanvasAction::DeleteEdge { from, to })
                    }
                    None => {}
                }
            });
        }
        {
            // Dismissing via Esc or clicking outside acts as Cancel and reverts uncommitted preview edits
            let c = self.clone();
            self.inspector.connect_closed(move |_| {
                if !c.insp_resolved.replace(true) {
                    c.emit(CanvasAction::InspectorCancel);
                }
            });
        }
    }

    pub fn update_hint(&self) {
        let text = {
            let st = self.state.borrow();
            if let Some(ref src) = st.connect_source {
                tf("Click target node to connect from '{src}'", &[("src", src)])
            } else {
                match st.tool {
                    CanvasTool::Select => {
                        t("Click a node/edge to inspect, or drag from its + port to link")
                    }
                    CanvasTool::AddNode => {
                        t("Click anywhere on the canvas to add a new node in the active scope")
                    }
                    CanvasTool::ConnectEdge => t("Click a source node to start connecting an edge"),
                }
            }
        };
        self.hint_pill.set_label(&text);
    }

    pub fn refresh_translations(&self) {
        self.btn_select.set_tooltip_text(Some(&t("Select / Inspect (V)")));
        self.btn_add_node.set_tooltip_text(Some(&t("Add Node (N)")));
        self.btn_connect.set_tooltip_text(Some(&t("Connect Edge (E)")));
        self.btn_style.set_tooltip_text(Some(&t("Global Diagram Style")));
        self.btn_zoom_in.set_tooltip_text(Some(&t("Zoom In")));
        self.btn_zoom_out.set_tooltip_text(Some(&t("Zoom Out")));
        self.btn_zoom_fit.set_tooltip_text(Some(&t("Fit to View")));
        self.style_title_label.set_label(&t("Global Diagram Style"));
        self.graph_type_label.set_label(&t("Graph Type"));
        {
            let prev = self.graph_type_dropdown.selected();
            self.suppress_style_signals.set(true);
            self.graph_type_dropdown
                .set_model(Some(&graph_type_string_list()));
            self.graph_type_dropdown.set_selected(prev.min(5));
            self.suppress_style_signals.set(false);
        }
        self.add_subgraph_content
            .set_label(&t("Insert Subgraph / Cluster"));
        self.bg_label.set_label(&t("Background"));
        self.font_label.set_label(&t("Font Family"));
        self.size_label.set_label(&t("Font Size"));
        self.layout_routing_label.set_label(&t("Layout & Routing"));
        self.splines_label.set_label(&t("Edge Routing"));
        self.overlap_label.set_label(&t("Overlap Removal"));
        self.neato_mode_label.set_label(&t("Neato Mode"));
        {
            let prev_sp = self.splines_dropdown.selected();
            let prev_ov = self.overlap_dropdown.selected();
            let prev_md = self.neato_mode_dropdown.selected();
            self.suppress_style_signals.set(true);
            self.splines_dropdown.set_model(Some(&splines_string_list()));
            self.splines_dropdown
                .set_selected(prev_sp.min((SPLINE_VALUES.len() - 1) as u32));
            self.overlap_dropdown.set_model(Some(&overlap_string_list()));
            self.overlap_dropdown
                .set_selected(prev_ov.min((OVERLAP_VALUES.len() - 1) as u32));
            self.neato_mode_dropdown
                .set_model(Some(&neato_mode_string_list()));
            self.neato_mode_dropdown
                .set_selected(prev_md.min((NEATO_MODE_VALUES.len() - 1) as u32));
            self.suppress_style_signals.set(false);
        }
        self.insp_label_caption.set_label(&t("Label"));
        self.insp_shape_caption.set_label(&t("Shape"));
        self.insp_fill_caption.set_label(&t("Fill Color"));
        self.insp_style_caption.set_label(&t("Style"));
        self.insp_delete_content.set_label(&t("Delete"));
        self.insp_delete_btn.set_tooltip_text(Some(&t("Delete")));
        self.insp_cancel_btn.set_label(&t("Cancel"));
        self.insp_ok_btn.set_label(&t("OK"));
        self.update_hint();
    }
}

fn graph_type_string_list() -> gtk4::StringList {
    let items = [
        t("Directed Graph (digraph)"),
        t("Undirected Graph (graph)"),
        t("Strict Directed (strict digraph)"),
        t("Strict Undirected (strict graph)"),
        t("Tree (Hierarchical)"),
        t("DAG (Acyclic Directed)"),
    ];
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk4::StringList::new(&refs)
}

fn splines_string_list() -> gtk4::StringList {
    let items = [
        t("Default"),
        t("Curved Splines (spline)"),
        t("Orthogonal (ortho)"),
        t("Polyline (polyline)"),
        t("Arcs (curved)"),
        t("Straight Lines (line)"),
        t("None (none)"),
    ];
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk4::StringList::new(&refs)
}

fn overlap_string_list() -> gtk4::StringList {
    let items = [
        t("Default"),
        t("Triangulation / Prism (prism)"),
        t("Voronoi (voronoi)"),
        t("Scale (scale)"),
        t("Compress (compress)"),
        t("Avoid Overlap (false)"),
        t("Allow Overlap (true)"),
    ];
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk4::StringList::new(&refs)
}

fn neato_mode_string_list() -> gtk4::StringList {
    let items = [
        t("Default"),
        t("Stress Majorization (major)"),
        t("Kamada-Kawai (KK)"),
        t("Hierarchical / DigCoLa (hier)"),
        t("Constrained / IPSEP-CoLa (ipsep)"),
    ];
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    gtk4::StringList::new(&refs)
}

fn spline_dropdown_index(val: &str) -> u32 {
    let low = val.trim().to_ascii_lowercase();
    let norm = match low.as_str() {
        "true" => "spline",
        "false" => "line",
        other => other,
    };
    SPLINE_VALUES
        .iter()
        .position(|v| v.eq_ignore_ascii_case(norm))
        .unwrap_or(0) as u32
}

fn overlap_dropdown_index(val: &str) -> u32 {
    let low = val.trim().to_ascii_lowercase();
    if low.starts_with("prism") {
        return 1;
    }
    OVERLAP_VALUES
        .iter()
        .position(|v| v.eq_ignore_ascii_case(&low))
        .unwrap_or(0) as u32
}

fn neato_mode_dropdown_index(val: &str) -> u32 {
    let trimmed = val.trim();
    NEATO_MODE_VALUES
        .iter()
        .position(|v| v.eq_ignore_ascii_case(trimmed))
        .unwrap_or(0) as u32
}

fn virtual_scroll_bounds(
    doc_w: f64,
    doc_h: f64,
    zoom: f64,
    vw: f64,
    vh: f64,
) -> (f64, f64, f64, f64) {
    let content_w = doc_w * zoom + CANVAS_PAD_X * 2.0;
    let content_h = doc_h * zoom + CANVAS_PAD_Y * 2.0;
    let upper_h = content_w.max(vw);
    let upper_v = content_h.max(vh);
    let max_h = (upper_h - vw).max(0.0);
    let max_v = (upper_v - vh).max(0.0);
    (upper_h, upper_v, max_h, max_v)
}

fn virtual_viewport_origin(
    doc_w: f64,
    doc_h: f64,
    zoom: f64,
    area_w: f64,
    area_h: f64,
    hadj_val: f64,
    vadj_val: f64,
) -> (f64, f64) {
    let (_, _, max_h, max_v) = virtual_scroll_bounds(doc_w, doc_h, zoom, area_w, area_h);
    let ox = if max_h <= 0.0 {
        (area_w - doc_w * zoom) / 2.0
    } else {
        CANVAS_PAD_X - hadj_val.clamp(0.0, max_h)
    };
    let oy = if max_v <= 0.0 {
        (area_h - doc_h * zoom) / 2.0
    } else {
        CANVAS_PAD_Y - vadj_val.clamp(0.0, max_v)
    };
    (ox, oy)
}

fn compute_fit_zoom(doc_w: f64, doc_h: f64, vw: f64, vh: f64) -> f64 {
    let sx = (vw - CANVAS_PAD_X * 2.0).max(40.0) / doc_w.max(1.0);
    let sy = (vh - CANVAS_PAD_Y * 2.0).max(40.0) / doc_h.max(1.0);
    sx.min(sy).clamp(MIN_ZOOM, 4.0)
}

fn rgba_to_hex(rgba: &gdk::RGBA) -> String {
    let r = (rgba.red().clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (rgba.green().clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (rgba.blue().clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::graphviz::render_dot;

    #[test]
    fn virtual_scroll_reaches_full_huge_svg_extents() {
        let doc_w = 20_000.0;
        let doc_h = 12_000.0;
        let vw = 800.0;
        let vh = 600.0;

        for zoom in [0.5, 1.0, 2.0] {
            let (_uh, _uv, max_h, max_v) = virtual_scroll_bounds(doc_w, doc_h, zoom, vw, vh);
            assert!(max_h > 0.0 && max_v > 0.0);

            // At scroll=0, SVG top-left (0,0) lands at (CANVAS_PAD_X, CANVAS_PAD_Y)
            let (ox0, oy0) = virtual_viewport_origin(doc_w, doc_h, zoom, vw, vh, 0.0, 0.0);
            assert!((ox0 - CANVAS_PAD_X).abs() < 1e-6);
            assert!((oy0 - CANVAS_PAD_Y).abs() < 1e-6);

            // At scroll=max, SVG bottom-right (doc_w, doc_h) lands inside viewport with symmetric margin
            let (ox1, oy1) = virtual_viewport_origin(doc_w, doc_h, zoom, vw, vh, max_h, max_v);
            let right_screen_x = ox1 + doc_w * zoom;
            let bottom_screen_y = oy1 + doc_h * zoom;
            assert!((right_screen_x - (vw - CANVAS_PAD_X)).abs() < 1e-6);
            assert!((bottom_screen_y - (vh - CANVAS_PAD_Y)).abs() < 1e-6);
        }
    }

    #[test]
    fn fit_to_view_eliminates_scroll_overflow_for_large_svg() {
        let doc_w = 18_000.0;
        let doc_h = 4_000.0;
        let vw = 900.0;
        let vh = 700.0;
        let fit = compute_fit_zoom(doc_w, doc_h, vw, vh);
        let (_uh, _uv, max_h, max_v) = virtual_scroll_bounds(doc_w, doc_h, fit, vw, vh);
        assert!(max_h <= 1e-6, "Expected zero horizontal overflow after fit, got {max_h}");
        assert!(max_v <= 1e-6, "Expected zero vertical overflow after fit, got {max_v}");
    }

    #[test]
    fn huge_graphviz_svg_renders_far_right_node_via_virtual_viewport() {
        let nodes: String = (0..40)
            .map(|i| format!("n{i} [label=\"Wide Node {i}\", style=filled, fillcolor=\"#1e3a8a\", fontcolor=\"#ffffff\"];"))
            .collect();
        let edges: String = (0..39).map(|i| format!("n{i} -> n{};", i + 1)).collect();
        let dot = format!("digraph Huge {{ rankdir=LR; {nodes} {edges} }}");

        let rendered = render_dot(&dot, "dot", "svg").expect("Graphviz should render huge graph");
        let svg = SvgDocument::from_svg_bytes(&rendered.bytes).expect("SvgDocument should parse huge SVG");
        assert!(svg.width > 8000.0, "Expected huge SVG width > 8000px, got {}", svg.width);

        let vw = 800.0;
        let vh = 400.0;
        let zoom = 1.0;
        let (_uh, _uv, max_h, max_v) = virtual_scroll_bounds(svg.width, svg.height, zoom, vw, vh);
        let (ox, oy) = virtual_viewport_origin(svg.width, svg.height, zoom, vw, vh, max_h, max_v);

        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, vw as i32, vh as i32)
            .expect("Cairo surface");
        {
            let cr = cairo::Context::new(&surface).expect("Cairo context");
            cr.set_source_rgb(1.0, 1.0, 1.0);
            let _ = cr.paint();
            cr.translate(ox, oy);
            cr.scale(zoom, zoom);
            let viewport = rsvg::Rectangle::new(0.0, 0.0, svg.width, svg.height);
            svg.handle
                .render_document(&cr, &viewport)
                .expect("librsvg should render far-right slice");
        }
        surface.flush();
        let data = surface.data().expect("surface pixels");
        // Verify dark blue pixels from the rightmost node (n39) are actually drawn near the right viewport margin
        let non_white_pixels = data
            .chunks_exact(4)
            .filter(|px| px[0] < 240 || px[1] < 240 || px[2] < 240)
            .count();
        assert!(
            non_white_pixels > 200,
            "Expected visible rendered ink from rightmost node at max scroll, got only {non_white_pixels} pixels"
        );
    }

    #[test]
    fn layout_routing_dropdown_index_mappings() {
        assert_eq!(spline_dropdown_index(""), 0);
        assert_eq!(spline_dropdown_index("true"), 1);
        assert_eq!(spline_dropdown_index("ortho"), 2);
        assert_eq!(spline_dropdown_index("false"), 5);
        assert_eq!(overlap_dropdown_index(""), 0);
        assert_eq!(overlap_dropdown_index("prism"), 1);
        assert_eq!(overlap_dropdown_index("prism1000"), 1);
        assert_eq!(overlap_dropdown_index("voronoi"), 2);
        assert_eq!(neato_mode_dropdown_index(""), 0);
        assert_eq!(neato_mode_dropdown_index("kk"), 2);
        assert_eq!(neato_mode_dropdown_index("hier"), 3);
        assert_eq!(neato_mode_dropdown_index("ipsep"), 4);
    }
}
