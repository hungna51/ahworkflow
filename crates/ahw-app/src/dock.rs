//! The right column's tab row (G5c E1): "Hoạt động khối" (the Inspector) and "Files". The tab
//! shown is remembered per workflow in `state/view.json`. G5d adds its tab as one more row of
//! [`TABS`] and one more arm in [`pane`].

use std::path::Path;

use ahw_core::settings::{self, Dock};
use dioxus::prelude::*;

use crate::strings::t;

/// The tabs in order: which pane, its label key, its `data-role`.
pub const TABS: &[(Dock, &str, &str)] = &[
    (Dock::Inspector, "inspector.activity", "dock-tab-inspector"),
    (Dock::Files, "dock.files", "dock-tab-files"),
];

/// The tab last shown for the workflow in `dir`; the Inspector when none was saved.
pub fn saved_dock(dir: &Path) -> Dock {
    settings::load_view(dir).map(|v| v.dock).unwrap_or_default()
}

/// Remembers `dock` for the workflow in `dir`, keeping its pan, zoom and split.
pub fn save_dock(dir: &Path, dock: Dock) {
    let view = settings::View {
        dock,
        ..settings::load_view(dir).unwrap_or_default()
    };
    if let Err(e) = settings::save_view(dir, &view) {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("view.json: {e}");
    }
}

/// Whether the Files pane of the workflow in `dir` shows the tree and the preview side by side.
pub fn saved_split(dir: &Path) -> bool {
    settings::load_view(dir).is_ok_and(|v| v.files_split)
}

/// Remembers the split of the Files pane for the workflow in `dir`, keeping the rest of the view.
pub fn save_split(dir: &Path, split: bool) {
    let view = settings::View {
        files_split: split,
        ..settings::load_view(dir).unwrap_or_default()
    };
    if let Err(e) = settings::save_view(dir, &view) {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("view.json: {e}");
    }
}

/// The pane shown instead of the Inspector's content; `None` for the Inspector itself. The Files
/// pane finds its workflow in the context of the canvas that draws it.
pub fn pane(dock: Dock) -> Option<Element> {
    match dock {
        Dock::Inspector => None,
        Dock::Files => Some(rsx! { crate::files_dock::FilesDock {} }),
    }
}

#[component]
pub fn DockTabs(current: Dock, on_pick: EventHandler<Dock>) -> Element {
    rsx! {
        div {
            class: "flex shrink-0 border-b border-[var(--border-c)]",
            role: "tablist",
            "aria-label": t("dock.tabs"),
            "data-role": "dock-tabs",
            for &(dock, label, role) in TABS {
                button {
                    key: "{role}",
                    class: if dock == current {
                        "border-b-2 border-[var(--accent-c)] px-3 py-2 font-semibold hover:bg-[var(--hover-bg)]"
                    } else {
                        "border-b-2 border-transparent px-3 py-2 text-[var(--text-muted)] hover:bg-[var(--hover-bg)]"
                    },
                    r#type: "button",
                    role: "tab",
                    "aria-selected": "{dock == current}",
                    "data-role": role,
                    onclick: move |_| on_pick.call(dock),
                    {t(label)}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use ahw_core::model::Workflow;

    use crate::inspector::Inspector;

    fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
        let mut dom = VirtualDom::new_with_props(app, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn block() -> ahw_core::model::Block {
        let wf = Workflow::from_json(
            r#"{"schema_version":1,"blocks":[{"id":"process-1","kind":"process","title":"Gom file"}]}"#,
        )
        .unwrap();
        wf.blocks[0].clone()
    }

    /// The right column as the canvas draws it, with `dock` shown.
    #[component]
    fn Column(dock: Dock) -> Element {
        rsx! {
            Inspector {
                dir: PathBuf::new(),
                block: Some(block()),
                width: 360,
                on_width: |_| {},
                on_rename: |_| {},
                tabs: rsx! { DockTabs { current: dock, on_pick: |_| {} } },
                other: pane(dock),
            }
        }
    }

    fn column(dock: Dock) -> String {
        render(Column, ColumnProps { dock })
    }

    /// The tag of the element with `data-role="<role>"`.
    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!(r#"data-role="{role}""#))
            .unwrap_or_else(|| panic!("no {role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    #[test]
    fn fl12_the_tab_row_names_both_panes_and_marks_the_chosen_one() {
        let html = column(Dock::Inspector);
        assert!(html.contains(r#"role="tablist""#) && html.contains(r#"data-role="dock-tabs""#));
        assert!(tag(&html, "dock-tab-inspector").contains(r#"aria-selected="true""#));
        assert!(tag(&html, "dock-tab-files").contains(r#"aria-selected="false""#));
        assert!(html.contains(t("inspector.activity")) && html.contains(t("dock.files")));
        assert!(!html.contains(r#"data-role="files-dock""#));

        let html = column(Dock::Files);
        assert!(tag(&html, "dock-tab-files").contains(r#"aria-selected="true""#));
        assert!(tag(&html, "dock-tab-inspector").contains(r#"aria-selected="false""#));
    }

    #[test]
    fn fl12_files_shows_its_pane_and_the_inspector_keeps_its_content() {
        let html = column(Dock::Files);
        assert!(html.contains(r#"data-role="files-dock""#));
        // Hidden, not removed: the Inspector's content and its state stay mounted.
        assert!(tag(&html, "inspector-head").contains(r#"class="hidden""#));
        assert!(html.contains(r#"data-role="inspector-block""#));
        assert!(html.contains("Gom file"));

        let html = column(Dock::Inspector);
        assert!(!tag(&html, "inspector-head").contains(r#"class="hidden""#));
    }

    #[test]
    fn fl12_each_workflow_remembers_its_own_tab() {
        let root = tempfile::tempdir().unwrap();
        let (a, b) = (root.path().join("a"), root.path().join("b"));
        assert_eq!(saved_dock(&a), Dock::Inspector);

        let pan = settings::View {
            pan_x: 5.0,
            zoom: 2.0,
            ..settings::View::default()
        };
        settings::save_view(&a, &pan).unwrap();
        save_dock(&a, Dock::Files);
        assert_eq!(saved_dock(&a), Dock::Files);
        assert_eq!(saved_dock(&b), Dock::Inspector);
        let v = settings::load_view(&a).unwrap();
        assert_eq!((v.pan_x, v.zoom), (5.0, 2.0));

        save_dock(&a, Dock::Inspector);
        assert_eq!(saved_dock(&a), Dock::Inspector);
    }

    #[test]
    fn fl12_the_canvas_draws_the_tab_row_from_the_saved_tab() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        std::fs::write(
            dir.join("workflow.json"),
            br#"{"schema_version":1,"blocks":[],"wires":[]}"#,
        )
        .unwrap();
        save_dock(dir, Dock::Files);

        #[component]
        fn Canvas(dir: PathBuf) -> Element {
            rsx! { crate::canvas::draw::WorkflowCanvas { dir, grid: false, editable: true } }
        }
        let html = render(
            Canvas,
            CanvasProps {
                dir: dir.to_path_buf(),
            },
        );
        assert!(html.contains(r#"data-role="dock-tabs""#), "{html}");
        assert!(tag(&html, "dock-tab-files").contains(r#"aria-selected="true""#));
        assert!(html.contains(r#"data-role="files-dock""#));
    }

    #[test]
    fn fl12_no_open_workflow_has_no_tab_row() {
        #[component]
        fn Empty() -> Element {
            rsx! {
                crate::tabs::Workspace {
                    entries: Vec::new(),
                    tabs: crate::tabs::Tabs::default(),
                    grid: true,
                    on_open: |_| {},
                    on_close: |_| {},
                    on_create: |_| {},
                    on_import: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Empty);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert!(!html.contains(r#"data-role="dock-tabs""#));
        assert!(!html.contains(r#"data-role="files-dock""#));
    }
}
