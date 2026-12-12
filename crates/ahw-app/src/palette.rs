//! Block palette: the registered block types grouped by role, dragged onto the canvas with
//! pointer events (G2 V21). Also loads `plugins/` at startup.

use std::path::Path;

use ahw_core::command::Command;
use ahw_core::context::{Context, Registration};
use ahw_core::model::Position;
use ahw_core::{plugin, registry};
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
}

pub const GROUPS: [Group; 5] = [
    Group::Input,
    Group::Tool,
    Group::Flow,
    Group::Approval,
    Group::Output,
];

impl Group {
    /// Built-in types are placed by name; anything else (process, every plugin) runs a tool.
    pub fn of(kind: &str) -> Self {
        match kind {
            "manual_input" | "folder_watch" => Self::Input,
            "if" | "split" | "merge" => Self::Flow,
            "approval" => Self::Approval,
            "write_files" => Self::Output,
            _ => Self::Tool,
        }
    }

    pub fn label(self) -> &'static str {
        t(match self {
            Self::Input => "palette.input",
            Self::Tool => "palette.tool",
            Self::Flow => "palette.flow",
            Self::Approval => "palette.approval",
            Self::Output => "palette.output",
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

/// The palette for `kinds`: one titled list per group, in group order.
pub fn palette(kinds: &[String], mut dragging: Option<Dragging>) -> Element {
    rsx! {
        nav {
            class: "w-48 shrink-0 overflow-y-auto border-r border-[var(--border-c)] bg-[var(--surface)] p-2 text-sm",
            "aria-label": t("palette.label"),
            "data-role": "palette",
            {GROUPS.iter().map(|&g| {
                let items: Vec<&String> = kinds.iter().filter(|k| Group::of(k) == g).collect();
                rsx! {
                    section {
                        key: "{g.label()}",
                        class: "mb-3",
                        "data-role": "palette-group",
                        "data-color": g.color(),
                        h2 {
                            class: "mb-1 border-l-4 pl-2 text-xs font-semibold text-[var(--text-muted)]",
                            style: "border-color:{g.color()}",
                            {g.label()}
                        }
                        ul {
                            {items.into_iter().map(|k| {
                                let kind = k.clone();
                                rsx! {
                                    li {
                                        key: "{k}",
                                        class: "mb-1 cursor-grab select-none rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)]",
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

/// The palette of the types registered in the app's [`Context`].
#[component]
pub fn BlockPalette() -> Element {
    let kinds = try_use_context::<Context>()
        .map(|ctx| registry::kinds(&ctx))
        .unwrap_or_default();
    let dragging = try_use_context::<Dragging>();
    palette(&kinds, dragging)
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
        for g in GROUPS {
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

    #[test]
    fn v21_04_drop_outside_the_canvas_gives_no_command() {
        let view = View::default();
        for at in [(-1.0, 10.0), (10.0, -1.0), (800.0, 10.0), (10.0, 600.0)] {
            let at = Point::new(at.0, at.1);
            assert_eq!(drop_command("if", at, (800.0, 600.0), view), None);
        }
    }
}
