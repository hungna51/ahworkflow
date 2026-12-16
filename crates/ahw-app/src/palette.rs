//! Block palette: the registered block types grouped by role, dragged onto the canvas with
//! pointer events (G2 V21). Also loads `plugins/` at startup.

#[cfg(test)]
use std::path::Path;

use ahw_core::command::Command;
use ahw_core::context::Context;
#[cfg(test)]
use ahw_core::context::Registration;
use ahw_core::model::Position;
#[cfg(test)]
use ahw_core::plugin;
use ahw_core::registry;
use dioxus::prelude::*;

use crate::canvas::geometry::{Point, View, snap};
use crate::strings::{kind_label, t};

/// The palette groups, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Input,
    Tool,
    Flow,
    Approval,
    Output,
    /// The `ai` block (G4): "Phòng AI".
    Ai,
}

pub const GROUPS: [Group; 6] = [
    Group::Input,
    Group::Tool,
    Group::Flow,
    Group::Approval,
    Group::Output,
    Group::Ai,
];

impl Group {
    /// Built-in types are placed by name; anything else (process, every plugin) runs a tool.
    pub fn of(kind: &str) -> Self {
        match kind {
            "manual_input" | "folder_watch" => Self::Input,
            "if" | "split" | "merge" => Self::Flow,
            "approval" => Self::Approval,
            "ai" => Self::Ai,
            "write_files" | "run_workflow" => Self::Output,
            _ => Self::Tool,
        }
    }

    /// [`Group::of`] as the app draws it: a plugin's source block makes jobs, so it sits
    /// with the inputs (G7 item 28). Reads the app's [`Context`]; without one it is `of`.
    pub fn shown(kind: &str) -> Self {
        let source = try_consume_context::<Context>()
            .and_then(|ctx| ahw_core::plugin::block_meta(&ctx, kind))
            .is_some_and(|m| m.source);
        if source { Self::Input } else { Self::of(kind) }
    }

    pub fn label(self) -> &'static str {
        t(match self {
            Self::Input => "palette.input",
            Self::Tool => "palette.tool",
            Self::Flow => "palette.flow",
            Self::Approval => "palette.approval",
            Self::Output => "palette.output",
            Self::Ai => "palette.ai",
        })
    }

    /// The room colours of the prototype (`ROOM_TYPES` in `docs/prototype`).
    pub fn color(self) -> &'static str {
        match self {
            Self::Input => "#22c55e",
            Self::Tool => "#f59e0b",
            Self::Flow => "#a855f7",
            Self::Approval => "#ec4899",
            Self::Output => "#06b6d4",
            Self::Ai => "#7aaaff",
        }
    }
}

/// The block type being dragged from the palette, shared by the palette and the canvas.
#[derive(Clone, Copy)]
pub struct Dragging(pub Signal<Option<String>>);

/// Messages of the plugins that failed to load at startup.
#[derive(Clone)]
pub struct PluginErrors(pub Vec<String>);

/// Registers every `<dir>/<name>/plugin.toml` on its own, so one broken plugin hides only
/// itself. Returns the registrations to keep alive and one message per failed plugin.
/// Only the tests use it now: the app loads through `PluginManager` (G5b P6).
#[cfg(test)]
pub fn load_plugins(ctx: &Context, dir: &Path) -> (Vec<Registration>, Vec<String>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return (Vec::new(), Vec::new());
    };
    let mut dirs: Vec<_> = read
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|d| d.join("plugin.toml").is_file())
        .collect();
    dirs.sort();
    let (mut regs, mut errors) = (Vec::new(), Vec::new());
    for d in dirs {
        match plugin::load(ctx, &d) {
            Ok(r) => regs.extend(r),
            Err(e) => errors.push(format!("{} {e}", t("palette.plugin_error"))),
        }
    }
    (regs, errors)
}

/// The command for dropping `kind` at `at` (relative to the canvas element of `size`):
/// a block at the snapped canvas point, or `None` when the drop is outside the canvas.
pub fn drop_command(kind: &str, at: Point, size: (f64, f64), view: View) -> Option<Command> {
    if !(0.0..size.0).contains(&at.x) || !(0.0..size.1).contains(&at.y) {
        return None;
    }
    let c = view.to_canvas(at);
    Some(Command::AddBlock {
        kind: kind.to_owned(),
        position: Position {
            x: snap(c.x),
            y: snap(c.y),
        },
    })
}

/// The block types for `kinds`: one titled list per group, in group order.
pub fn palette(kinds: &[String], mut dragging: Option<Dragging>) -> Element {
    rsx! {
        nav {
            class: "flex flex-wrap gap-x-6 gap-y-2 text-xs",
            "aria-label": t("palette.label"),
            "data-role": "palette",
            {GROUPS.iter().map(|&g| {
                let items: Vec<&String> = kinds.iter().filter(|k| Group::shown(k) == g).collect();
                if items.is_empty() {
                    return rsx! {};
                }
                rsx! {
                    section {
                        key: "{g.label()}",
                        class: "min-w-36",
                        "data-role": "palette-group",
                        "data-color": g.color(),
                        h2 {
                            class: "mb-1 border-l-4 pl-2 text-xs font-semibold text-[var(--text-muted)]",
                            style: "border-color:{g.color()}",
                            {g.label()}
                        }
                        ul { class: "flex flex-wrap gap-1",
                            {items.into_iter().map(|k| {
                                let kind = k.clone();
                                rsx! {
                                    li {
                                        key: "{k}",
                                        class: "cursor-grab select-none rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1 hover:bg-[var(--hover-bg)]",
                                        style: "border-left:4px solid {g.color()};touch-action:none",
                                        "data-role": "palette-item",
                                        "data-kind": "{k}",
                                        onpointerdown: move |_| {
                                            if let Some(Dragging(s)) = dragging.as_mut() {
                                                s.set(Some(kind.clone()));
                                            }
                                        },
                                        {kind_label(k)}
                                    }
                                }
                            })}
                        }
                    }
                }
            })}
        }
    }
}

/// The "Thêm khối" drawer: the palette under a title and a close button. Dragging an entry onto
/// the canvas adds the block, as the fixed column did.
pub fn add_drawer(
    kinds: &[String],
    dragging: Option<Dragging>,
    on_close: impl FnMut(MouseEvent) + 'static,
) -> Element {
    rsx! {
        div {
            // Lies over the top of the canvas (it sits inside that frame), at most half as tall, so it
            // never pushes the board down; press and wheel stop here so the canvas neither cancels a drag nor zooms.
            class: "absolute inset-x-3 top-3 z-20 max-h-[50%] space-y-2.5 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] p-3 shadow-lg",
            "data-role": "add-drawer",
            onpointerdown: |e| e.stop_propagation(),
            onpointerup: |e| e.stop_propagation(),
            onwheel: |e| e.stop_propagation(),
            div { class: "flex items-center justify-between text-xs",
                span { class: "font-semibold", {t("palette.title")} }
                button {
                    class: "rounded border border-[var(--border-c)] px-2 py-0.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "drawer-close",
                    onclick: on_close,
                    {t("palette.close")}
                }
            }
            {palette(kinds, dragging)}
        }
    }
}

/// The drawer of the types registered in the app's [`Context`].
#[component]
pub fn AddDrawer(on_close: EventHandler<()>) -> Element {
    // A plugin switched off leaves the list, and one switched on joins it.
    let _ = try_use_context::<crate::plugins_page::Rev>().map(|r| (r.0)());
    let kinds = try_use_context::<Context>()
        .map(|ctx| registry::kinds(&ctx))
        .unwrap_or_default();
    let dragging = try_use_context::<Dragging>();
    add_drawer(&kinds, dragging, move |_| on_close.call(()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[component]
    fn Palette(kinds: Vec<String>) -> Element {
        palette(&kinds, None)
    }

    fn html(kinds: Vec<String>) -> String {
        let mut dom = VirtualDom::new_with_props(Palette, PaletteProps { kinds });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// `(group colour, kinds)` per group, in page order.
    fn groups(html: &str) -> Vec<(String, Vec<String>)> {
        html.split("data-role=\"palette-group\"")
            .skip(1)
            .map(|g| {
                let color = g.split("data-color=\"").nth(1).unwrap();
                let kinds = g
                    .split("data-kind=\"")
                    .skip(1)
                    .map(|k| k[..k.find('"').unwrap()].to_owned())
                    .collect();
                (color[..color.find('"').unwrap()].to_owned(), kinds)
            })
            .collect()
    }

    #[test]
    fn v21_01_palette_lists_registered_kinds_in_five_groups_with_prototype_colours() {
        let ctx = Context::new();
        let _regs = registry::register_builtins(&ctx).unwrap();
        let _approval = registry::register_approval(&ctx).unwrap();
        let html = html(registry::kinds(&ctx));
        let s = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            groups(&html),
            vec![
                ("#22c55e".to_owned(), s(&["folder_watch", "manual_input"])),
                ("#f59e0b".to_owned(), s(&["process"])),
                ("#a855f7".to_owned(), s(&["if", "merge", "split"])),
                ("#ec4899".to_owned(), s(&["approval"])),
                ("#06b6d4".to_owned(), s(&["write_files"])),
            ]
        );
        for g in GROUPS.iter().filter(|g| **g != Group::Ai) {
            assert!(
                html.contains(g.label()),
                "missing group title {}",
                g.label()
            );
        }
        assert!(html.contains(&kind_label("manual_input")));
    }

    #[test]
    fn v21_02_drop_on_canvas_adds_the_block_at_the_snapped_canvas_point() {
        let view = View::new(Point::new(100.0, 50.0), 2.0);
        // Screen (334, 176) is canvas (117, 63), snapped to (120, 60).
        let cmd = drop_command("process", Point::new(334.0, 176.0), (800.0, 600.0), view);
        assert_eq!(
            cmd,
            Some(Command::AddBlock {
                kind: "process".to_owned(),
                position: Position { x: 120.0, y: 60.0 },
            })
        );
    }

    #[test]
    fn v21_03_valid_plugin_joins_the_tool_group_and_a_broken_one_gives_one_error() {
        let tmp = tempfile::tempdir().unwrap();
        let good = tmp.path().join("good");
        let bad = tmp.path().join("bad");
        fs::create_dir_all(&good).unwrap();
        fs::create_dir_all(&bad).unwrap();
        fs::write(
            good.join("plugin.toml"),
            "[[block]]\nkind = \"stamp\"\ncommand = [\"stamp.exe\"]\n",
        )
        .unwrap();
        fs::write(bad.join("plugin.toml"), "[[block]\nkind = \"broken\"\n").unwrap();

        let ctx = Context::new();
        let _builtins = registry::register_builtins(&ctx).unwrap();
        let (_regs, errors) = load_plugins(&ctx, tmp.path());

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("bad"), "{errors:?}");
        let html = html(registry::kinds(&ctx));
        let tool = &groups(&html)[1];
        assert_eq!(tool.0, Group::Tool.color());
        assert!(tool.1.contains(&"stamp".to_owned()));
        assert!(!html.contains("broken"));
    }

    #[test]
    fn v21_03_missing_plugins_folder_is_not_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let (regs, errors) = load_plugins(&Context::new(), &tmp.path().join("plugins"));
        assert!(regs.is_empty() && errors.is_empty());
    }

    // G2c step 5 (P-05 to P-07): the "Thêm khối" drawer replaces the fixed palette column.

    #[component]
    fn Drawer(kinds: Vec<String>) -> Element {
        add_drawer(&kinds, None, |_| {})
    }

    fn drawer_html(kinds: Vec<String>) -> String {
        let mut dom = VirtualDom::new_with_props(Drawer, DrawerProps { kinds });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn p06_the_open_drawer_lists_the_registered_kinds_in_four_coloured_groups() {
        let ctx = Context::new();
        let _regs = registry::register_builtins(&ctx).unwrap();
        let html = drawer_html(registry::kinds(&ctx));
        assert!(html.contains("data-role=\"add-drawer\""), "{html}");
        let s = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            groups(&html),
            vec![
                ("#22c55e".to_owned(), s(&["folder_watch", "manual_input"])),
                ("#f59e0b".to_owned(), s(&["process"])),
                ("#a855f7".to_owned(), s(&["if", "merge", "split"])),
                ("#06b6d4".to_owned(), s(&["write_files"])),
            ]
        );
        for title in ["Đầu vào", "Chạy Tool", "Điều phối", "Đầu ra"] {
            assert!(html.contains(title), "missing group title {title}");
        }
        // The same entries as the old column: dragged with a press, so each one has a kind.
        assert_eq!(html.matches("data-role=\"palette-item\"").count(), 7);
    }

    /// G2c-7: the drawer lies over the canvas and takes at most half of it, so it never pushes the
    /// board down.
    #[test]
    fn g2c7_the_drawer_overlays_the_canvas_and_is_at_most_half_as_tall() {
        let html = drawer_html(Vec::new());
        let at = html.find("data-role=\"add-drawer\"").unwrap();
        let tag = &html[html[..at].rfind('<').unwrap()..at];
        let class = |c: &str| tag.split(['"', ' ']).any(|x| x == c);
        assert!(
            class("absolute") && class("max-h-[50%]") && class("overflow-auto"),
            "{tag}"
        );
        assert!(class("z-20"), "above the wires and blocks: {tag}");
    }

    #[test]
    fn p05_the_drawer_has_a_title_and_a_close_button() {
        let html = drawer_html(Vec::new());
        assert!(html.contains("Thêm module"), "{html}");
        let close = html
            .find("data-role=\"drawer-close\"")
            .expect("close button");
        assert!(html[close..].contains("Đóng"));
        assert!(html[..close].rfind("<button").is_some());
    }

    #[test]
    fn p07_a_drop_lands_where_the_pointer_is_at_any_zoom_and_pan() {
        let size = (900.0, 500.0);
        let at = Point::new(333.0, 207.0);
        for (pan, zoom) in [
            (Point::new(0.0, 0.0), 1.0),
            (Point::new(100.0, 50.0), 2.0),
            (Point::new(-250.0, 80.0), 0.5),
            (Point::new(40.0, -300.0), 3.0),
            (Point::new(7.0, 9.0), 0.25),
        ] {
            let view = View::new(pan, zoom);
            let want = Command::AddBlock {
                kind: "split".to_owned(),
                position: Position {
                    x: snap((at.x - pan.x) / zoom),
                    y: snap((at.y - pan.y) / zoom),
                },
            };
            assert_eq!(
                drop_command("split", at, size, view),
                Some(want),
                "pan {pan:?} zoom {zoom}"
            );
        }
    }

    #[test]
    fn v21_04_drop_outside_the_canvas_gives_no_command() {
        let view = View::default();
        for at in [(-1.0, 10.0), (10.0, -1.0), (800.0, 10.0), (10.0, 600.0)] {
            let at = Point::new(at.0, at.1);
            assert_eq!(drop_command("if", at, (800.0, 600.0), view), None);
        }
    }

    /// A-25: the Add drawer has the "Phòng AI" group once the `ai` block is registered, and
    /// draws no empty group before.
    #[test]
    fn a25_02_the_ai_group_is_drawn_only_when_the_block_is_registered() {
        let ctx = Context::new();
        let _regs = registry::register_builtins(&ctx).unwrap();
        let before = html(registry::kinds(&ctx));
        assert!(!before.contains(Group::Ai.label()) && !before.contains("#7aaaff"));
        let _ai = registry::register_ai(&ctx).unwrap();
        let after = html(registry::kinds(&ctx));
        assert!(after.contains(Group::Ai.label()));
        assert!(groups(&after).contains(&("#7aaaff".to_owned(), vec!["ai".to_owned()])));
    }
    /// PL-24: the drawer lists the block types now registered, so a plugin switched off is gone
    /// from it and comes back when switched on.
    #[test]
    fn pl24_the_drawer_has_no_block_of_a_switched_off_plugin() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("plugins").join("echo");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("plugin.toml"),
            "[[block]]\nkind = \"stamp\"\ncommand = [\"stamp.exe\"]\n",
        )
        .unwrap();
        let ctx = Context::new();
        let _builtins = registry::register_builtins(&ctx).unwrap();
        let manager = ahw_core::plugins::PluginManager::new(ctx.clone(), tmp.path());
        assert!(drawer_html(registry::kinds(&ctx)).contains("stamp"));
        manager.set_enabled("echo", false).unwrap();
        let off = drawer_html(registry::kinds(&ctx));
        assert!(!off.contains("stamp") && off.contains("process"), "{off}");
        manager.set_enabled("echo", true).unwrap();
        assert!(drawer_html(registry::kinds(&ctx)).contains("stamp"));
    }

    #[test]
    fn f3_wheel_on_add_drawer_does_not_zoom_canvas_while_canvas_still_zooms() {
        use dioxus::html::{
            PlatformEventData, SerializedHtmlEventConverter, SerializedWheelData,
            set_event_converter,
        };
        use dioxus_core::{
            AttributeValue, ElementId, Event as DomEvent, Template, TemplateAttribute,
            TemplateNode, WriteMutations,
        };
        use std::collections::HashMap;
        use std::rc::Rc;
        use std::sync::Once;

        static INIT: Once = Once::new();
        INIT.call_once(|| set_event_converter(Box::new(SerializedHtmlEventConverter)));

        #[derive(Default)]
        struct Roles {
            ids: HashMap<String, ElementId>,
            stack: Vec<TemplateNode>,
        }

        impl Roles {
            fn record(&mut self, node: &TemplateNode, id: ElementId) {
                if let TemplateNode::Element { attrs, .. } = node {
                    for attr in *attrs {
                        if let TemplateAttribute::Static {
                            name: "data-role",
                            value,
                            ..
                        } = attr
                        {
                            self.ids.insert((*value).to_owned(), id);
                        }
                    }
                }
            }
        }

        impl WriteMutations for Roles {
            fn append_children(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn assign_node_id(&mut self, path: &'static [u8], id: ElementId) {
                if let Some(mut node) = self.stack.last().copied() {
                    for &idx in path {
                        if let TemplateNode::Element { children, .. } = node {
                            node = children[idx as usize];
                        }
                    }
                    self.record(&node, id);
                }
            }
            fn create_placeholder(&mut self, _: ElementId) {
                self.stack.push(TemplateNode::Dynamic { id: 0 });
            }
            fn create_text_node(&mut self, _: &str, _: ElementId) {
                self.stack.push(TemplateNode::Dynamic { id: 0 });
            }
            fn load_template(&mut self, template: Template, index: usize, id: ElementId) {
                let node = template.roots[index];
                self.record(&node, id);
                self.stack.push(node);
            }
            fn replace_node_with(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn replace_placeholder_with_nodes(&mut self, _: &'static [u8], m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn insert_nodes_after(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn insert_nodes_before(&mut self, _: ElementId, m: usize) {
                let keep = self.stack.len().saturating_sub(m);
                self.stack.truncate(keep);
            }
            fn set_attribute(
                &mut self,
                name: &'static str,
                _: Option<&'static str>,
                value: &AttributeValue,
                id: ElementId,
            ) {
                if name == "data-role"
                    && let AttributeValue::Text(role) = value
                {
                    self.ids.insert(role.clone(), id);
                }
            }
            fn set_node_text(&mut self, _: &str, _: ElementId) {}
            fn create_event_listener(&mut self, _: &'static str, _: ElementId) {}
            fn remove_event_listener(&mut self, _: &'static str, _: ElementId) {}
            fn remove_node(&mut self, _: ElementId) {}
            fn push_root(&mut self, _: ElementId) {}
        }

        #[component]
        fn CanvasWithDrawer() -> Element {
            let mut zooms = use_context_provider(|| Signal::new(0usize));
            rsx! {
                div {
                    "data-role": "canvas",
                    onwheel: move |_| *zooms.write() += 1,
                    AddDrawer { on_close: |_| {} }
                }
            }
        }

        let mut dom = VirtualDom::new(CanvasWithDrawer);
        let mut roles = Roles::default();
        dom.rebuild(&mut roles);
        let canvas_id = *roles.ids.get("canvas").expect("canvas id");
        let drawer_id = *roles.ids.get("add-drawer").expect("add-drawer id");
        let palette_id = *roles.ids.get("palette").expect("palette id");

        let wheel = || {
            let data = SerializedWheelData {
                mouse: Default::default(),
                delta_mode: 0,
                delta_x: 0.0,
                delta_y: -120.0,
                delta_z: 0.0,
            };
            let any: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(data)));
            DomEvent::new(any, true)
        };

        // Scrolling inside the AddDrawer (directly on it or on its child list) must not zoom canvas.
        dom.runtime().handle_event("wheel", wheel(), drawer_id);
        dom.runtime().handle_event("wheel", wheel(), palette_id);
        let zooms_after_drawer =
            dom.in_scope(ScopeId::APP, || (consume_context::<Signal<usize>>())());
        assert_eq!(
            zooms_after_drawer, 0,
            "wheel in AddDrawer must not zoom canvas"
        );

        // Scrolling on the canvas itself still zooms as before.
        dom.runtime().handle_event("wheel", wheel(), canvas_id);
        let zooms_after_canvas =
            dom.in_scope(ScopeId::APP, || (consume_context::<Signal<usize>>())());
        assert_eq!(zooms_after_canvas, 1, "wheel on canvas still zooms");
    }
}

/// G7 L5, LN-32 (docs/specs/G7-tien-trinh-nghe-cua-plugin/tests.md).
#[cfg(test)]
mod g7_tests {
    use super::*;

    const G7_PLUGIN: &str = r#"
    [listen]
    command = ["nghe.exe", "listen"]
    
    [[block]]
    kind = "ln-nguon"
    source = true
    outputs = [{ name = "don", type = "json" }]
    config = { nguon = "N1", so = 5, bat = true }
    
    [[block]]
    kind = "ln-cho"
    wait = true
    inputs = [{ name = "in", type = "json" }]
    outputs = [{ name = "out", type = "json" }]
    
    [[block]]
    kind = "ln-thuong"
    command = ["x"]
    inputs = [{ name = "in", type = "json" }]
    "#;

    /// Renders what `app` builds, inside a runtime.
    fn ssr(app: impl Fn() -> Element + 'static) -> String {
        #[derive(Clone)]
        struct App(std::rc::Rc<dyn Fn() -> Element>);
        impl PartialEq for App {
            fn eq(&self, other: &Self) -> bool {
                std::rc::Rc::ptr_eq(&self.0, &other.0)
            }
        }
        #[allow(non_snake_case)]
        fn Root(app: App) -> Element {
            (app.0)()
        }
        let mut dom = VirtualDom::new_with_props(Root, App(std::rc::Rc::new(app)));
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The listening test plugin, loaded into `ctx` from a temp folder.
    fn plugin(ctx: &Context) -> (tempfile::TempDir, Vec<ahw_core::context::Registration>) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("plugin.toml"), G7_PLUGIN).unwrap();
        let regs = ahw_core::plugin::load_info(ctx, &dir).unwrap().regs;
        (tmp, regs)
    }

    #[test]
    fn ln_32_a_source_block_of_a_plugin_is_in_the_input_group() {
        let ctx = Context::new();
        let _builtins = registry::register_builtins(&ctx).unwrap();
        let (_tmp, _regs) = plugin(&ctx);
        let kinds = registry::kinds(&ctx);
        let html = ssr(move || {
            use_context_provider(|| ctx.clone());
            palette(&kinds, None)
        });
        let group_of = |kind: &str| {
            let at = html
                .find(&format!("data-kind=\"{kind}\""))
                .unwrap_or_else(|| panic!("no {kind}"));
            let head = html[..at].rfind("data-role=\"palette-group\"").unwrap();
            let color = &html[head..at];
            GROUPS
                .iter()
                .copied()
                .find(|g| color.contains(&format!("data-color=\"{}\"", g.color())))
                .unwrap()
        };
        assert_eq!(group_of("ln-nguon"), Group::Input);
        assert_eq!(group_of("manual_input"), Group::Input);
        assert_eq!(
            group_of("ln-thuong"),
            Group::Tool,
            "an ordinary block stays where it was"
        );
        assert_eq!(group_of("ln-cho"), Group::Tool);
    }

    #[test]
    fn ln_32_no_new_text_says_khoi() {
        let keys = [
            "plugins.listen",
            "plugins.listen_note",
            "plugins.listen_line",
            "plugins.listen_running",
            "plugins.listen_idle",
            "plugins.ceiling",
            "plugins.ceiling_help",
            "plugins.ceiling_bad",
            "status.parked",
            "status.parked_title",
            "status.ev_listener_exited",
            "status.ev_awaiting_plugin",
            "status.ev_resumed",
        ];
        for key in keys {
            let text = t(key);
            assert_ne!(text, key, "{key} has no text");
            assert!(!text.to_lowercase().contains("khối"), "{key}: {text}");
        }
        let ctx = Context::new();
        let (_tmp, _regs) = plugin(&ctx);
        for f in registry::get(&ctx, "ln-nguon").unwrap().fields() {
            let text = format!("{} {}", f.label, f.help).to_lowercase();
            assert!(!text.contains("khối"), "{text}");
        }
    }

    #[test]
    fn rw25_run_workflow_in_output_group_with_vietnamese_label() {
        let ctx = Context::new();
        let _builtins = registry::register_builtins(&ctx).unwrap();
        let _rw = registry::register_run_workflow(&ctx).unwrap();
        let kinds = registry::kinds(&ctx);
        let html = ssr(move || {
            use_context_provider(|| ctx.clone());
            palette(&kinds, None)
        });
        assert_eq!(Group::of("run_workflow"), Group::Output);
        let at = html
            .find("data-kind=\"run_workflow\"")
            .expect("run_workflow card in palette");
        let head = html[..at].rfind("data-role=\"palette-group\"").unwrap();
        let section = &html[head..];
        assert!(
            section[..section.find("data-kind=\"run_workflow\"").unwrap()]
                .contains(&format!("data-color=\"{}\"", Group::Output.color())),
            "run_workflow must sit under Output group"
        );
        let card_end = at + html[at..].find("</li>").unwrap();
        let card = &html[at..card_end];
        assert!(
            card.contains("Gọi workflow"),
            "palette card must say Gọi workflow: {card}"
        );
        assert!(html.contains("Đầu ra"), "{html}");
    }
}
