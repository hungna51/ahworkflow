//! V39: accessibility checks. `unnamed_controls` is shared by the screen tests of every
//! module; the CSS checks compute contrast from the colour variables of `assets/app.css`.
//! Locked tests, see docs/specs/G2-canvas/tests.md.

/// End of the tag that starts at `from` (index of its `>`), skipping `>` inside quotes.
fn tag_end(html: &str, from: usize) -> usize {
    let mut quoted = false;
    for (i, c) in html[from..].char_indices() {
        match c {
            '"' => quoted = !quoted,
            '>' if !quoted => return from + i,
            _ => {}
        }
    }
    html.len()
}

/// Value of attribute `name` in an opening tag, if present.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    Some(&tag[at..at + tag[at..].find('"')?])
}

/// Text of an HTML fragment with its tags removed.
fn text(fragment: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in fragment.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Opening tag of every `button`, `input`, `select` and `textarea` in `html` that has no
/// accessible name: no `aria-label`, no `aria-labelledby`, no `<label>` for it or around it,
/// and (buttons only) no text.
pub fn unnamed_controls(html: &str) -> Vec<String> {
    let mut bad = Vec::new();
    let mut at = 0;
    while let Some(i) = html[at..].find('<') {
        let start = at + i;
        at = start + 1;
        let name: String = html[at..]
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        if !matches!(name.as_str(), "button" | "input" | "select" | "textarea") {
            continue;
        }
        let end = tag_end(html, start);
        let tag = &html[start..end];
        if name == "input" && attr(tag, "type") == Some("hidden") {
            continue;
        }
        let labelled = ["aria-label", "aria-labelledby"]
            .iter()
            .any(|a| attr(tag, a).is_some_and(|v| !v.trim().is_empty()));
        let by_for = attr(tag, "id").is_some_and(|id| {
            let key = format!(" for=\"{id}\"");
            html.match_indices(&key).any(|(i, _)| {
                html[..i]
                    .rfind('<')
                    .is_some_and(|o| html[o..].starts_with("<label"))
            })
        });
        let before = &html[..start];
        let wrapped = before.matches("<label").count() > before.matches("</label>").count();
        let has_text = name == "button"
            && html[end..]
                .find("</button>")
                .is_some_and(|close| !text(&html[end + 1..end + close]).trim().is_empty());
        if !(labelled || by_for || wrapped || has_text) {
            bad.push(tag.to_owned());
        }
    }
    bad
}

/// Panics naming every control in `html` without an accessible name.
pub fn assert_controls_named(html: &str) {
    let bad = unnamed_controls(html);
    assert!(bad.is_empty(), "controls without a name: {bad:#?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;

    use ahw_core::catalog;
    use ahw_core::context::Context;
    use ahw_core::settings::Theme;
    use dioxus::prelude::*;

    use crate::run::Hosts;
    use crate::shell::Shell;
    use crate::tabs::{Tabs, WorkflowList, Workspace};

    const CSS: &str = include_str!("../assets/app.css");
    const BACKGROUNDS: [&str; 5] = [
        "--bg",
        "--surface",
        "--surface-2",
        "--sidebar",
        "--hover-bg",
    ];

    #[test]
    fn the_checker_finds_unnamed_controls_and_accepts_named_ones() {
        let named = r#"<button>Chạy</button><button aria-label="Đóng"><svg></svg></button>
            <input aria-label="Tên"/><label class="x" for="n">Tên</label><input id="n"/>
            <label>Lưới <input type="checkbox"/></label><input type="hidden"/>
            <select aria-labelledby="h"><option>a</option></select><button title="x>y">Ok</button>"#;
        assert!(unnamed_controls(named).is_empty(), "{named}");

        let unnamed = r#"<button><svg></svg></button><input id="z"/><select><option>a</option></select>
            <textarea></textarea><button aria-label=" ">x</button>"#;
        assert_eq!(unnamed_controls(unnamed).len(), 4, "{unnamed}");
    }

    /// `--name: #rrggbb` variables of the block that starts at `selector`.
    fn theme(selector: &str) -> HashMap<String, [f64; 3]> {
        let start = CSS
            .find(&format!("{selector} {{"))
            .unwrap_or_else(|| panic!("{selector} missing"));
        let block = &CSS[start..start + CSS[start..].find('}').unwrap()];
        block
            .split(';')
            .filter_map(|decl| {
                let (name, value) = decl.split_once(':')?;
                let hex = value.trim().strip_prefix('#')?;
                let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
                let rgb = [channel(0)?, channel(2)?, channel(4)?].map(f64::from);
                let name = name.trim();
                Some((name[name.find("--")?..].to_owned(), rgb))
            })
            .collect()
    }

    /// WCAG 2 contrast ratio of two sRGB colours.
    fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
        let lum = |c: [f64; 3]| {
            let lin = c.map(|v| {
                let v = v / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    fn assert_contrast(fg: &str, min: f64) {
        for selector in [".theme-dark", ".theme-light"] {
            let vars = theme(selector);
            let colour = |n: &str| {
                *vars
                    .get(n)
                    .unwrap_or_else(|| panic!("{selector} lacks {n}"))
            };
            for bg in BACKGROUNDS {
                let ratio = contrast(colour(fg), colour(bg));
                assert!(
                    ratio >= min,
                    "{selector}: {fg} on {bg} is {ratio:.2}:1, want {min}:1"
                );
            }
        }
    }

    #[test]
    fn the_contrast_formula_matches_known_values() {
        let (black, white) = ([0.0; 3], [255.0; 3]);
        assert!((contrast(black, white) - 21.0).abs() < 1e-9);
        assert!((contrast(white, white) - 1.0).abs() < 1e-9);
        // #767676 on white is the WCAG reference grey at 4.54:1.
        assert!((contrast([118.0; 3], white) - 4.54).abs() < 0.01);
    }

    #[test]
    fn v39_03_focus_visible_draws_an_outline_of_3_to_1_in_both_themes() {
        let at = CSS.find(":focus-visible {").expect(":focus-visible rule");
        let rule = &CSS[at..at + CSS[at..].find('}').unwrap()];
        let outline = rule
            .split(';')
            .find(|d| d.contains("outline:"))
            .expect("focus outline");
        assert!(!outline.contains("none"), "{outline}");
        let var = outline
            .split("var(")
            .nth(1)
            .and_then(|v| v.split(')').next())
            .expect("outline colour comes from a variable");
        assert_contrast(var, 3.0);
    }

    #[test]
    fn v39_04_main_and_muted_text_reach_4_5_to_1_in_both_themes() {
        assert_contrast("--text", 4.5);
        assert_contrast("--text-muted", 4.5);
    }

    #[test]
    fn v39_05_reduced_motion_turns_animation_and_transition_off() {
        let at = CSS
            .find("@media (prefers-reduced-motion: reduce)")
            .expect("reduced-motion media query");
        let block = &CSS[at..at + CSS[at..].find("}\n").unwrap()];
        assert!(block.contains("*, *::before, *::after"), "{block}");
        for prop in [
            "animation-duration: 0.01ms !important",
            "transition-duration: 0.01ms !important",
        ] {
            assert!(block.contains(prop), "{prop} missing: {block}");
        }
    }

    #[component]
    fn MainFrame(entries: Vec<catalog::Entry>, tabs: Tabs) -> Element {
        use_context_provider(Hosts::default);
        use_context_provider(Context::new);
        let sidebar_entries = entries.clone();
        rsx! {
            Shell {
                theme: Theme::Dark,
                sidebar: rsx! {
                    WorkflowList {
                        entries: sidebar_entries,
                        on_open: |_| {},
                        on_create: |_| {},
                        on_import: |_| {},
                        on_rename: |_| {},
                        on_delete: |_| {},
                    }
                },
                Workspace { entries, tabs, grid: true, on_open: |_| {}, on_close: |_| {}, on_create: |_| {}, on_import: |_| {} }
            }
        }
    }

    /// The main window with one open workflow of two wired blocks.
    fn main_frame() -> (tempfile::TempDir, String) {
        let root = tempfile::tempdir().unwrap();
        let dir: PathBuf = catalog::create(root.path(), "Alpha").unwrap();
        std::fs::write(
            dir.join("workflow.json"),
            r#"{"schema_version":1,"blocks":[
                {"id":"a","kind":"manual_input","title":"Nhập đơn","position":{"x":40,"y":40},
                 "outputs":[{"name":"text","type":"text"}]},
                {"id":"b","kind":"process","position":{"x":300,"y":40},
                 "inputs":[{"name":"in","type":"text"}]}],
               "wires":[{"from":"a.text","to":"b.in"}]}"#,
        )
        .unwrap();
        let entries = catalog::list(root.path()).unwrap();
        let mut tabs = Tabs::default();
        tabs.open(dir);

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let _in_rt = rt.enter();
        let mut dom = VirtualDom::new_with_props(MainFrame, MainFrameProps { entries, tabs });
        dom.rebuild_in_place();
        (root, dioxus_ssr::render(&dom))
    }

    #[test]
    fn v39_01_every_control_of_the_main_window_has_a_name() {
        let (_root, h) = main_frame();
        assert!(
            h.contains("data-role=\"frame-toolbar\""),
            "pane rendered: {h}"
        );
        assert_controls_named(&h);

        let mut dom = VirtualDom::new_with_props(
            MainFrame,
            MainFrameProps {
                entries: Vec::new(),
                tabs: Tabs::default(),
            },
        );
        dom.rebuild_in_place();
        let empty = dioxus_ssr::render(&dom);
        assert!(empty.contains("data-role=\"no-workflows\""), "{empty}");
        assert_controls_named(&empty);
    }

    #[test]
    fn v39_02_tab_order_of_the_main_window_follows_reading_order() {
        let (_root, h) = main_frame();
        // No positive tabindex: Tab then walks the DOM, which is laid out in reading order.
        let mut from = 0;
        while let Some(i) = h[from..].find("tabindex=\"") {
            let at = from + i + "tabindex=\"".len();
            let value: i32 = h[at..at + h[at..].find('"').unwrap()].parse().unwrap();
            assert!(value <= 0, "tabindex={value} breaks reading order");
            from = at;
        }
        // Title bar, left bar, tabs, run bar, palette, canvas, inspector: top to bottom, left to right.
        let order = [
            "data-role=\"logo\"",
            "data-role=\"bell\"",
            "data-role=\"list-create\"",
            "data-role=\"tab\"",
            "data-role=\"run\"",
            "data-role=\"frame-toolbar\"",
            "data-role=\"block\"",
            "data-role=\"inspector\"",
        ];
        let positions: Vec<usize> = order
            .iter()
            .map(|m| h.find(m).unwrap_or_else(|| panic!("{m} missing")))
            .collect();
        for (pair, names) in positions.windows(2).zip(order.windows(2)) {
            assert!(pair[0] < pair[1], "{} comes after {}", names[0], names[1]);
        }
    }

    #[test]
    fn h07_canvas_and_inspector_frames_12px_apart_theme_colours_and_no_fake_features() {
        let (_root, h) = main_frame();
        let open = |role: &str| {
            let at = h
                .find(&format!("data-role=\"{role}\""))
                .unwrap_or_else(|| panic!("no {role}"));
            &h[h[..at].rfind('<').unwrap()..at + h[at..].find('>').unwrap()]
        };
        // The canvas frame has a 12px margin all round; the Inspector adds none on its left.
        assert!(open("canvas-frame").contains(" m-3 ") || open("canvas-frame").contains("\"m-3 "));
        let inspector = open("inspector");
        assert!(
            inspector.contains("my-3") && inspector.contains("mr-3") && !inspector.contains("ml-"),
            "{inspector}"
        );
        // Header to the end of the pane: theme variables only, and no tab, Files,
        // bell or assistant the app does not have yet.
        let pane = &h[h.find("data-role=\"workflow-header\"").unwrap()..];
        let header = &pane[..pane.find("data-role=\"canvas-frame\"").unwrap()];
        let side = &h[h.find("data-role=\"inspector\"").unwrap()..];
        assert!(!header.contains('#') && !side.contains('#'), "a raw colour");
        for fake in [
            "Model &amp; Chi phí",
            "Quản lý",
            "data-role=\"bell\"",
            "assistant",
        ] {
            assert!(!pane.contains(fake), "{fake}");
        }
    }

    /// G2c-7: in a 375px window the Inspector stacks under the board, the pane scrolls, and the
    /// board keeps a floor of height, so nothing is squeezed to nothing or cut off.
    #[test]
    fn g2c7_a_narrow_window_stacks_scrolls_and_keeps_the_board_a_height() {
        let (_root, h) = main_frame();
        let open = |role: &str| {
            let at = h
                .find(&format!("data-role=\"{role}\""))
                .unwrap_or_else(|| panic!("no {role}"));
            let tag = &h[h[..at].rfind('<').unwrap()..at];
            tag.split(['"', ' ']).map(str::to_owned).collect::<Vec<_>>()
        };
        let has = |role: &str, class: &str| open(role).iter().any(|c| c == class);
        assert!(has("canvas-frame", "max-sm:flex-none"));
        assert!(has("canvas", "max-sm:min-h-64"));
        // Its saved width is an inline style; this wins over it, so the panel is not wider than the pane.
        assert!(has("inspector", "max-sm:!w-auto"));
        // The row that holds the frame and the Inspector: found as the parent of the frame.
        let at = h.find("data-role=\"canvas-frame\"").unwrap();
        let before = &h[..h[..at].rfind('<').unwrap()];
        let row = &before[before.rfind("<div").unwrap()..];
        let row = &row[..row.find('>').unwrap()];
        for class in [
            "flex-col",
            "sm:flex-row",
            "overflow-x-hidden",
            "overflow-y-auto",
            "sm:overflow-visible",
        ] {
            assert!(
                row.split(['"', ' ']).any(|c| c == class),
                "{class} in {row}"
            );
        }
    }

    #[test]
    fn v39_06_blocks_and_wires_have_descriptive_labels() {
        let (_root, h) = main_frame();
        let labels = |role: &str| -> Vec<String> {
            let mut out = Vec::new();
            let mut from = 0;
            let key = format!("data-role=\"{role}\"");
            while let Some(i) = h[from..].find(&key) {
                let at = from + i;
                let start = h[..at].rfind('<').unwrap();
                let tag = &h[start..tag_end(&h, start)];
                out.push(attr(tag, "aria-label").unwrap_or_default().to_owned());
                from = at + key.len();
            }
            out
        };
        let blocks = labels("block");
        assert_eq!(blocks.len(), 2);
        assert!(blocks[0].contains("Nhập đơn"), "named by title: {blocks:?}");
        assert!(
            !blocks[1].trim().is_empty(),
            "untitled block named by its type"
        );
        let wires = labels("wire");
        assert_eq!(wires.len(), 1);
        assert!(
            wires[0].contains("a.text") && wires[0].contains("b.in"),
            "a wire names both ends: {wires:?}"
        );
    }

    // G4 T17, A-26 (docs/specs/G4-phong-ai-model/tests.md): the new controls of G4.

    /// Index of the first element with `data-role="<role>"`, and its tag name.
    fn element(h: &str, role: &str) -> (usize, String) {
        let at = h
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("{role} missing: {h}"));
        let open = h[..at].rfind('<').unwrap();
        let name = h[open + 1..]
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect();
        (at, name)
    }

    /// Named, no positive tabindex, every role a native control (so Tab and Enter reach it),
    /// and the roles appear in `order` in the DOM, which is the Tab order.
    fn assert_keyboard_reachable(h: &str, order: &[&str]) {
        assert_controls_named(h);
        assert!(
            !h.contains("tabindex=\"1") && !h.contains("tabindex=\"2"),
            "a positive tabindex"
        );
        let mut last = 0;
        for role in order {
            let (at, tag) = element(h, role);
            assert!(
                matches!(tag.as_str(), "button" | "input" | "select"),
                "{role} is a <{tag}>, not usable from the keyboard"
            );
            assert!(at > last, "{role} is out of reading order");
            last = at;
        }
    }

    #[test]
    fn a26_01_the_view_tab_row_is_named_and_comes_before_the_board() {
        let (_root, h) = main_frame();
        let (row, _) = element(&h, "view-tabs");
        let tag = &h[h[..row].rfind('<').unwrap()..tag_end(&h, row)];
        assert!(
            attr(tag, "aria-label").is_some_and(|v| !v.trim().is_empty()),
            "{tag}"
        );
        assert_keyboard_reachable(&h, &["tab", "view-tab"]);
        assert!(element(&h, "view-tab").0 < element(&h, "frame-toolbar").0);
    }

    #[component]
    fn CostFrame(view: crate::model_cost::CostView) -> Element {
        rsx! { crate::model_cost::CostTab { view, on_action: |_| {} } }
    }

    #[test]
    fn a26_02_model_cards_assign_buttons_and_the_jobs_box_are_named_and_in_order() {
        use ahw_core::ai::models::{ModelEdit, Models, blank};
        let root = tempfile::tempdir().unwrap();
        let wf = root.path().join("wf");
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(
            wf.join("workflow.json"),
            r#"{"schema_version":1,"blocks":[
                {"id":"b","kind":"ai","title":"Tóm tắt","config":{"model":"m1"}},
                {"id":"c","kind":"ai","config":{"model":null}}],"wires":[]}"#,
        )
        .unwrap();
        let models = Models::open(root.path().join("models.json"));
        let mut def = blank();
        (def.id, def.name, def.model_id) = ("m1".into(), "Model Một".into(), "m1-x".into());
        models.apply(ModelEdit::Insert { index: 0, def }).unwrap();
        let c = crate::model_cost::CostController::new(wf, models, Context::new());

        let mut dom = VirtualDom::new_with_props(
            CostFrame,
            CostFrameProps {
                view: c.view.clone(),
            },
        );
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-role=\"cost-model\""), "{h}");
        assert_keyboard_reachable(
            &h,
            &[
                "cost-target",
                "assign-all",
                "cost-undo",
                "cost-block",
                "cost-range",
                "cost-jobs",
                "override-in",
                "override-out",
            ],
        );
    }

    #[component]
    fn ModelsFrame(view: crate::models_page::ModelsView) -> Element {
        rsx! {
            crate::settings::SettingsFrame {
                settings: ahw_core::settings::Settings::default(),
                page: crate::settings::Page::Models,
                models: view,
                on_select: |_| {},
                on_change: |_| {},
                on_close: |_| {},
            }
        }
    }

    #[test]
    fn a26_03_the_model_and_api_page_is_named_and_in_order() {
        let mut m = ahw_core::ai::models::blank();
        (m.id, m.name, m.endpoint) = (
            "m1".into(),
            "Model Một".into(),
            "https://api.openai.com/v1".into(),
        );
        let view = crate::models_page::ModelsView {
            saved_models: vec![m.clone()],
            models: vec![m],
            editing: Some("m1".into()),
            ..Default::default()
        };
        let mut dom = VirtualDom::new_with_props(ModelsFrame, ModelsFrameProps { view });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-role=\"model-edit-form\""), "{h}");
        assert_keyboard_reachable(
            &h,
            &[
                "settings-close",
                "settings-find",
                "settings-nav",
                "model-new",
                "model-edit",
                "model-name-input",
                "model-id-input",
                "provider-key-input",
                "key-save",
                "model-test",
                "model-remove",
                "cli-rescan",
            ],
        );
    }

    // G5a T9, E-26 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): the new controls of G5a
    // have a name, follow reading order for Tab and work from the keyboard.

    /// Like `assert_keyboard_reachable`, and a `<label>` that wraps a field counts as the field
    /// (the label text is its name). No control is a styled `div` or `span` that only a mouse
    /// reaches, and none is taken out of the Tab order.
    fn assert_tab_order(h: &str, order: &[&str]) {
        assert_controls_named(h);
        for bad in [
            "tabindex=\"1",
            "tabindex=\"2",
            "tabindex=\"-1",
            "role=\"button\"",
        ] {
            assert!(!h.contains(bad), "{bad}");
        }
        let mut last = 0;
        for role in order {
            let (at, tag) = element(h, role);
            let native = match tag.as_str() {
                "button" | "input" | "select" => true,
                "label" => {
                    let inside = &h[at..at + h[at..].find("</label>").unwrap()];
                    inside.contains("<input") || inside.contains("<select")
                }
                _ => false,
            };
            assert!(native, "{role} is a <{tag}>, not usable from the keyboard");
            assert!(at > last, "{role} is out of reading order");
            last = at;
        }
    }

    /// Every dialog says what it is about, by `aria-label` or `aria-labelledby`.
    fn assert_dialogs_named(h: &str) {
        for role in ["role=\"dialog\"", "role=\"alertdialog\""] {
            for (at, _) in h.match_indices(role) {
                let open = h[..at].rfind('<').unwrap();
                let tag = &h[open..tag_end(h, open)];
                assert!(
                    ["aria-label", "aria-labelledby"]
                        .iter()
                        .any(|a| attr(tag, a).is_some_and(|v| !v.trim().is_empty())),
                    "a dialog without a name: {tag}"
                );
            }
        }
    }

    fn render<P: Clone + 'static>(app: fn(P) -> Element, props: P) -> String {
        let mut dom = VirtualDom::new_with_props(app, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn PageFrame(page: crate::settings::Page) -> Element {
        rsx! {
            crate::settings::SettingsFrame {
                settings: ahw_core::settings::Settings::default(),
                page,
                on_select: |_| {},
                on_change: |_| {},
                on_close: |_| {},
            }
        }
    }

    #[test]
    fn e26_01_the_time_zone_manual_offset_and_date_boxes_are_named_and_in_order() {
        let h = render(
            PageFrame,
            PageFrameProps {
                page: crate::settings::Page::General,
            },
        );
        assert_tab_order(
            &h,
            &[
                "settings-close",
                "settings-find",
                "settings-nav",
                "lang-zone",
                "lang-date",
            ],
        );
        // The box of an offset shows with one (G29).
        #[component]
        fn OffsetFrame() -> Element {
            rsx! {
                crate::settings::SettingsFrame {
                    settings: ahw_core::settings::Settings { utc_offset_min: Some(330), ..Default::default() },
                    page: crate::settings::Page::General,
                    on_select: |_| {},
                    on_change: |_| {},
                    on_close: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new(OffsetFrame);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_tab_order(&h, &["lang-zone", "lang-manual", "lang-date"]);
        let (at, _) = element(&h, "lang-manual");
        assert!(
            h[at..].contains("aria-invalid"),
            "a wrong offset is announced"
        );
    }

    #[component]
    fn StorageFrame(step: crate::storage_page::Step) -> Element {
        rsx! {
            crate::storage_page::StorageView {
                retention: Some(30),
                data_dir: PathBuf::from("data"),
                step,
                running: 1,
                error: None,
                on_retention: |_| {},
                on_open: |_| {},
                on_clean: |_| {},
                on_answer: |_| {},
                on_dismiss: |_| {},
            }
        }
    }

    #[test]
    fn e26_02_the_retention_box_clean_now_and_its_confirm_box_are_named_and_in_order() {
        use crate::storage_page::{Report, Step};
        use ahw_core::retention::{Item, Plan};

        let plan = Plan {
            jobs: vec![Item {
                workflow: "a".into(),
                job: "j1".into(),
                bytes: 10,
                files: 1,
                paths: vec![PathBuf::from("j1")],
            }],
            total_bytes: 10,
        };
        let h = render(
            StorageFrame,
            StorageFrameProps {
                step: Step::Confirm(plan),
            },
        );
        assert_tab_order(
            &h,
            &[
                "open-data-dir",
                "retention-select",
                "purge-now",
                "purge-cancel",
                "purge-ok",
            ],
        );
        assert_dialogs_named(&h);
        assert!(h.contains("aria-modal=\"true\""));

        let done = Step::Done(Report {
            moved: 1,
            failed: vec![("a/j2".into(), "khóa".into())],
            ..Report::default()
        });
        let h = render(StorageFrame, StorageFrameProps { step: done });
        assert_tab_order(
            &h,
            &[
                "open-data-dir",
                "retention-select",
                "purge-now",
                "purge-dismiss",
            ],
        );
    }

    #[component]
    fn ActionsFrame(rows: Vec<ahw_core::actions::Action>) -> Element {
        let can = vec![true, false];
        rsx! {
            crate::actions_page::ActionsTable {
                rows,
                can,
                days: vec![1_797_204_600_000],
                by: None,
                day: None,
                display: ahw_core::format::Display {
                    offset_min: 0,
                    date: ahw_core::format::DateFormat::Dmy,
                },
                error: None,
                on_by: |_| {},
                on_day: |_| {},
                on_undo: |_| {},
            }
        }
    }

    #[test]
    fn e26_03_the_log_filters_and_undo_buttons_are_named_and_in_order() {
        use ahw_core::actions::{Action, Actor};

        let rows = vec![
            Action::now(Actor::User, "add_block", "workflow/a", "thêm khối"),
            Action::now(Actor::Assistant, "set_key", "model/m1", "đặt khóa"),
        ];
        let h = render(ActionsFrame, ActionsFrameProps { rows });
        assert_tab_order(&h, &["actions-by", "actions-day", "action-undo"]);
        assert_eq!(
            h.matches("data-role=\"action-undo\"").count(),
            1,
            "where it works"
        );
    }

    #[test]
    fn e26_04_the_key_buttons_key_box_and_confirm_boxes_are_named_and_in_order() {
        use ahw_core::command::{KeySource, KeyStatus};

        let mut m = ahw_core::ai::models::blank();
        (m.id, m.name, m.endpoint) = (
            "m1".into(),
            "Model Một".into(),
            "https://api.openai.com/v1".into(),
        );
        let view = crate::models_page::ModelsView {
            keys: vec![(
                "m1".into(),
                Ok(KeyStatus {
                    source: KeySource::Stored,
                    stored: true,
                }),
            )],
            confirm: Some(crate::models_page::Confirm {
                id: "m1".into(),
                name: "Model Một".into(),
                affected: vec![],
                has_key: true,
            }),
            ask_reveal: Some("m1".into()),
            ask_delete_key: Some("m1".into()),
            editing: Some("m1".into()),
            saved_models: vec![m.clone()],
            models: vec![m],
            ..Default::default()
        };
        let h = render(ModelsFrame, ModelsFrameProps { view });
        assert_tab_order(
            &h,
            &[
                "settings-close",
                "settings-nav",
                "model-new",
                "model-edit",
                "model-name-input",
                "model-id-input",
                "key-reveal",
                "key-delete",
                "key-reveal-cancel",
                "key-reveal-ok",
                "key-delete-cancel",
                "key-delete-ok",
                "model-test",
                "model-remove",
                "model-cancel",
                "model-ok",
                "cli-rescan",
            ],
        );
        assert_dialogs_named(&h);
        let view = crate::models_page::ModelsView {
            add_open: true,
            ..Default::default()
        };
        let h = render(ModelsFrame, ModelsFrameProps { view });
        assert_tab_order(
            &h,
            &[
                "provider-select",
                "provider-key-input",
                "catalog-pick",
                "fetch-models",
                "custom-model-input",
                "model-add",
            ],
        );
        // The box a key is typed in always covers the text, and the browser keeps it to itself.
        let (at, tag) = element(&h, "provider-key-input");
        assert_eq!(tag, "input");
        let open = h[..at].rfind('<').unwrap();
        let input = &h[open..tag_end(&h, open)];
        assert_eq!(attr(input, "type"), Some("password"), "{input}");
        assert_eq!(attr(input, "autocomplete"), Some("off"), "{input}");
        assert_eq!(h.matches("type=\"password\"").count(), 1);
    }
    // G5c F6, FL-19 (docs/specs/G5-khung-plugin-tro-ly/g5c-tests.md): the Files pane.

    #[component]
    fn FilesFrame(model: crate::files_model::DockModel) -> Element {
        rsx! { crate::files_dock::DockView { model } }
    }

    #[test]
    fn fl19_the_files_pane_is_named_in_tab_order_with_one_stop_in_the_tree() {
        use crate::files_dock::RealFs;
        use crate::files_model::DockModel;
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("sub")).unwrap();
        std::fs::write(d.path().join("a.txt"), "x").unwrap();
        std::fs::write(d.path().join("b.dxf"), "x").unwrap();
        let mut m = DockModel::new(d.path().to_owned(), Default::default(), &RealFs);
        m.split = true;
        m.open_file(std::path::Path::new("b.dxf"), &RealFs);
        // Back on the Files tab: split keeps the file beside the tree.
        m.pick_tab(None);
        let h = render(FilesFrame, FilesFrameProps { model: m });
        // The tab row, then quick open, split, picker, refresh: native controls with names. The
        // tree line is a `li` that holds a button (the W3C tree pattern); the preview's button
        // comes after the tree.
        assert_keyboard_reachable(
            &h,
            &["files-plus", "files-split", "files-root", "files-refresh"],
        );
        assert!(h.find("role=\"tab\"").unwrap() < h.find("files-plus").unwrap());
        let item = h.find("data-role=\"files-item\"").unwrap();
        let button = item + h[item..].find("<button").unwrap();
        assert!(
            h.find("files-refresh").unwrap() < item
                && button < h.find("files-open-external").unwrap()
        );
        let tree = &h[h.find("role=\"tree\"").unwrap()..];
        let tree = &tree[..tree.find("</ul>").unwrap()];
        assert_eq!(
            tree.matches("tabindex=\"0\"").count(),
            1,
            "one Tab stop in the tree"
        );
        assert_eq!(
            h.matches("tabindex=\"0\"").count(),
            2,
            "and one in the tab row"
        );
        assert!(h.contains("role=\"tree\"") && h.contains("role=\"treeitem\""));
        // The split button says whether it is on, to a screen reader too.
        assert!(h.contains("aria-pressed"));
    }
    // G5b P8, PL-26 (docs/specs/G5-khung-plugin-tro-ly/g5b-tests.md): the controls of the plugins.

    #[component]
    fn PluginsFrame(rows: Vec<ahw_core::plugins::Row>, step: crate::plugins_page::Step) -> Element {
        rsx! {
            crate::plugins_page::PluginsView {
                rows,
                path: String::new(),
                step,
                notice: None,
                error: None,
                adding: true,
                on_path: |_| {},
                on_install: |_| {},
                on_toggle: |_| {},
                on_remove: |_| {},
                on_answer: |_| {},
            }
        }
    }

    fn plugin_rows() -> Vec<ahw_core::plugins::Row> {
        ["alpha", "beta"]
            .map(|id| ahw_core::plugins::Row {
                id: id.into(),
                title: id.to_uppercase(),
                version: "1.0".into(),
                description: "d".into(),
                blocks: 1,
                tools: 0,
                tabs: 1,
                status: ahw_core::plugins::Status::Enabled,
            })
            .to_vec()
    }

    /// A manager over a data folder holding plugin `p` with every setting kind and two tabs.
    fn plugin_p() -> (tempfile::TempDir, ahw_core::plugins::PluginManager) {
        let data = tempfile::tempdir().unwrap();
        let dir = data.path().join("plugins/p");
        std::fs::create_dir_all(&dir).unwrap();
        let kinds = ["text", "number", "bool", "choice", "dir", "secret"];
        let mut toml = String::from(
            "[[block]]\nkind = \"kp\"\ncommand = [\"x\"]\n\n[[tab]]\nname = \"t\"\ntitle = \"Tab P\"\ncommand = [\"x\"]\n",
        );
        for k in kinds {
            toml += &format!(
                "\n[[setting]]\nkey = \"{k}\"\nlabel = \"Mục {k}\"\nkind = \"{k}\"\n{}",
                if k == "choice" {
                    "choices = [\"a\", \"b\"]\n"
                } else {
                    ""
                }
            );
        }
        std::fs::write(dir.join("plugin.toml"), toml).unwrap();
        let m = ahw_core::plugins::PluginManager::new(Context::new(), data.path());
        (data, m)
    }

    #[test]
    fn pl26_01_the_plugin_list_install_box_and_both_confirmation_cards_are_named_and_in_order() {
        use crate::plugins_page::Step;
        let (_data, m) = plugin_p();
        let rows = plugin_rows();
        let h = render(
            PluginsFrame,
            PluginsFrameProps {
                rows: rows.clone(),
                step: Step::Idle,
            },
        );
        assert_keyboard_reachable(
            &h,
            &[
                "plugin-new",
                "plugin-path",
                "plugin-pick-dir",
                "plugin-pick-zip",
                "plugin-install",
                "plugin-remove",
                "plugin-switch",
            ],
        );
        let src = m.info("p").unwrap();
        let step = Step::Install {
            from: "p".into(),
            info: src,
        };
        let h = render(
            PluginsFrame,
            PluginsFrameProps {
                rows: rows.clone(),
                step,
            },
        );
        assert_keyboard_reachable(
            &h,
            &[
                "plugin-path",
                "plugin-install",
                "plugin-install-cancel",
                "plugin-install-ok",
                "plugin-switch",
            ],
        );
        let step = Step::Remove {
            id: "alpha".into(),
            title: "ALPHA".into(),
            usage: Default::default(),
        };
        let h = render(PluginsFrame, PluginsFrameProps { rows, step });
        assert_keyboard_reachable(
            &h,
            &[
                "plugin-path",
                "plugin-install",
                "plugin-remove-cancel",
                "plugin-remove-ok",
                "plugin-switch",
            ],
        );
    }

    #[test]
    fn pl28_35_replace_card_is_named_and_keyboard_reachable() {
        use crate::plugins_page::Step;
        let (_data, m) = plugin_p();
        let rows = plugin_rows();
        let info = m.info("p").unwrap();
        let preview = ahw_core::plugins::ReplacePreview {
            info,
            already_installed: true,
            old_version: Some("1.0.0".into()),
            removed_blocks: vec!["kp_old".into()],
            removed_tools: vec!["t_old".into()],
            removed_usage: Default::default(),
            settings: Default::default(),
        };
        let step = Step::Replace {
            from: "p".into(),
            preview,
        };
        let h = render(PluginsFrame, PluginsFrameProps { rows, step });
        assert_keyboard_reachable(
            &h,
            &[
                "plugin-path",
                "plugin-install",
                "plugin-replace-cancel",
                "plugin-replace-ok",
                "plugin-switch",
            ],
        );
    }

    #[component]
    fn SettingsFrame(decls: Vec<ahw_core::plugin::SettingDecl>) -> Element {
        rsx! {
            crate::plugins_page::PluginSettingsView {
                decls,
                values: Default::default(),
                saved: vec!["secret".to_owned()],
                epoch: 0,
                error: None,
                on_input: |_| {},
            }
        }
    }

    #[test]
    fn pl26_02_every_setting_box_of_a_plugin_page_is_named_and_in_declaration_order() {
        let (_data, m) = plugin_p();
        let decls = m.info("p").unwrap().settings;
        let h = render(SettingsFrame, SettingsFrameProps { decls });
        assert_keyboard_reachable(
            &h,
            &[
                "setting-text",
                "setting-number",
                "setting-bool",
                "setting-choice",
                "setting-dir",
                "setting-secret-clear",
            ],
        );
    }

    #[component]
    fn TabFrame(state: crate::plugin_tab::State) -> Element {
        rsx! { crate::plugin_tab::TabArea { title: "Tab P", state, on_retry: |()| {}, on_action: |_| {} } }
    }

    #[test]
    fn pl26_03_the_tab_buttons_and_the_left_bar_items_of_a_plugin_are_named_and_in_order() {
        use crate::plugin_tab::State;
        use ahw_core::plugin_tab::{Action, TabBody, TabView};
        let h = render(
            TabFrame,
            TabFrameProps {
                state: State::Failed("lỗi".into()),
            },
        );
        assert_keyboard_reachable(&h, &["plugin-tab-retry"]);
        let action = |label: &str| Action {
            label: label.into(),
            command: vec!["x".into()],
        };
        let view = TabView {
            body: TabBody::Table {
                columns: vec!["A".into()],
                rows: vec![vec!["1".into()]],
            },
            actions: vec![action("Làm mới"), action("Xuất")],
            truncated: false,
        };
        let h = render(
            TabFrame,
            TabFrameProps {
                state: State::Ready(view),
            },
        );
        assert_keyboard_reachable(&h, &["plugin-tab-action"]);
        assert_eq!(h.matches("data-role=\"plugin-tab-action\"").count(), 2);
        // The table card scrolls sideways, so it takes the keyboard (arrow keys) and is named.
        let (_, card) = element(&h, "plugin-tab-scroll");
        assert_eq!(card, "div");
        let tag = &h[h[..h.find("data-role=\"plugin-tab-scroll\"").unwrap()]
            .rfind('<')
            .unwrap()..];
        assert!(tag.contains("tabindex=\"0\""), "{tag}");

        let navs = vec![
            crate::shell::PluginNav {
                plugin: "p".into(),
                tab: "t".into(),
                title: "Tab P".into(),
                icon: None,
            },
            crate::shell::PluginNav {
                plugin: "p".into(),
                tab: "u".into(),
                title: "Tab Q".into(),
                icon: None,
            },
        ];
        let html = dioxus_ssr::render_element(
            rsx! { Shell { theme: Theme::Dark, plugin_tabs: navs, "x" } },
        );
        let nav = &html[html.find("<nav").unwrap()..html.find("</nav>").unwrap()];
        assert_keyboard_reachable(
            nav,
            &["nav-workflow", "nav-plugin", "nav-settings", "nav-collapse"],
        );
        assert_eq!(nav.matches("data-role=\"nav-plugin\"").count(), 2);
    }
}

/// AS-32: the assistant's controls have names, Tab walks them in reading order, the message
/// area is a live region, and the key box hides what is typed.
#[test]
fn as32_assistant_controls_are_named_ordered_and_keyboard_reachable() {
    use crate::assistant::{BoxView, ChatBox};
    use crate::assistant_page::{AssistantForm, SkillsForm, load};
    use ahw_core::assistant::confirm::Card;
    use ahw_core::assistant::session::SessionInfo;
    use ahw_core::context::Context;
    use dioxus::prelude::*;
    use serde_json::json;

    #[component]
    fn BoxFrame(view: BoxView) -> Element {
        rsx! {
            ChatBox {
                view,
                on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                on_undo: |_| {}, on_close: |_| {},
            }
        }
    }
    #[component]
    fn PageFrame(view: crate::assistant_page::View) -> Element {
        rsx! {
            AssistantForm { view: view.clone(), keepwarm: 5, on_change: |_| {}, on_keepwarm: |_| {}, on_check: |_| {} }
            SkillsForm { view, on_change: |_| {}, on_open_skills: |_| {} }
        }
    }
    fn ssr(mut dom: VirtualDom) -> String {
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    let view = BoxView {
        lines: vec![],
        running: true,
        cards: vec![Card {
            id: "c".into(),
            tool: "set_key".into(),
            summary: "Đặt khóa".into(),
            args: json!({}),
            wants_secret: true,
        }],
        chats: vec![SessionInfo {
            id: "1".into(),
            title: "Chat cũ".into(),
            time_ms: 1,
        }],
        current: None,
        list_open: true,
        input: String::new(),
        error: None,
        undo: Some("dời khối a".into()),
    };
    let h = ssr(VirtualDom::new_with_props(BoxFrame, BoxFrameProps { view }));
    assert_controls_named(&h);
    // Nothing is walked out of order or removed from the keyboard.
    assert!(
        !h.contains("tabindex=\"-1\"") && !h.contains("tabindex=\"1"),
        "{h}"
    );
    assert!(h.contains("aria-live=\"polite\"") && h.contains("role=\"log\""));
    // Reading order: the bar (chats, new, close), the card, the undo button, the box, Stop (Send takes its place when idle).
    let order = [
        "chat-history",
        "chat-new",
        "assistant-close",
        "confirm-card",
        "confirm-allow",
        "assistant-undo",
        "assistant-input",
        "assistant-stop",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|m| {
            h.find(&format!("data-role=\"{m}\""))
                .unwrap_or_else(|| panic!("{m} missing"))
        })
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{order:?} {at:?}");
    assert!(
        h.contains("type=\"password\""),
        "the key box hides what is typed"
    );

    let idle = BoxView {
        lines: vec![],
        running: false,
        cards: vec![],
        chats: vec![],
        current: None,
        list_open: false,
        input: String::new(),
        error: None,
        undo: None,
    };
    let h = ssr(VirtualDom::new_with_props(
        BoxFrame,
        BoxFrameProps { view: idle },
    ));
    assert_controls_named(&h);
    assert!(h.find("assistant-input").unwrap() < h.find("assistant-send").unwrap());

    let dir = tempfile::tempdir().unwrap();
    let page = load(dir.path(), &Context::new(), None);
    let h = ssr(VirtualDom::new_with_props(
        PageFrame,
        PageFrameProps { view: page },
    ));
    assert_controls_named(&h);
    // Every control is a native one: a button, a box, a list, a check box.
    assert!(!h.contains("onclick") && !h.contains("role=\"button\""));
}

/// AD-37 (G5d2 M8): the controls of several chats have names, Tab walks them in reading order,
/// and a chat's state is said in words, not only shown in a colour.
#[test]
fn ad37_the_controls_of_many_chats_are_named_ordered_and_say_their_state_in_words() {
    use crate::assistant::{BoxView, ChatBox, DraftView, MultiView};
    use ahw_core::assistant::confirm::Card;
    use ahw_core::assistant::draft::Summary;
    use ahw_core::assistant::pool::{ChatCard, ChatInfo, ChatState};
    use dioxus::prelude::*;
    use serde_json::json;

    #[component]
    fn Frame(view: BoxView, multi: MultiView) -> Element {
        rsx! {
            ChatBox {
                view, multi,
                on_input: |_| {}, on_send: |_| {}, on_stop: |_| {}, on_new: |_| {},
                on_toggle_list: |_| {}, on_open_chat: |_| {}, on_decide: |_| {},
                on_undo: |_| {}, on_close: |_| {},
            }
        }
    }
    let chat = |id: &str, name: &str, state, has_draft| ChatInfo {
        id: id.into(),
        name: name.into(),
        state,
        has_draft,
    };
    let multi = MultiView {
        chats: vec![
            chat("1", "Việc A", ChatState::Running, false),
            chat("2", "Việc B", ChatState::WaitingConfirm, false),
            chat("3", "Việc C", ChatState::Idle, true),
        ],
        drafts: vec![DraftView {
            chat: "3".into(),
            chat_name: "Việc C".into(),
            workflow: "wf".into(),
            changes: 2,
            summary: Summary {
                blocks_added: vec!["x1".into()],
                ..Summary::default()
            },
            blocked: None,
        }],
        cards: vec![ChatCard {
            chat: "2".into(),
            chat_name: "Việc B".into(),
            card: Card {
                id: "c".into(),
                tool: "purge".into(),
                summary: "Dọn".into(),
                args: json!({}),
                wants_secret: false,
            },
        }],
    };
    let view = BoxView {
        lines: vec![],
        running: true,
        cards: vec![],
        chats: vec![],
        current: Some("3".into()),
        list_open: true,
        input: String::new(),
        error: None,
        undo: Some("dời khối a".into()),
    };
    let mut dom = VirtualDom::new_with_props(Frame, FrameProps { view, multi });
    dom.rebuild_in_place();
    let h = dioxus_ssr::render(&dom);
    assert_controls_named(&h);
    assert!(
        !h.contains("tabindex=\"-1\"") && !h.contains("tabindex=\"1"),
        "{h}"
    );
    assert!(h.contains("aria-live=\"polite\"") && h.contains("role=\"log\""));
    // Every state is a word, so a person who cannot tell the colours still knows.
    for words in [
        "Đang chạy",
        "Chờ xác nhận",
        "Nghỉ",
        "Có nháp chưa gộp",
        "aria-current=\"true\"",
    ] {
        assert!(h.contains(words), "{words}: {h}");
    }
    let order = [
        "chat-history",
        "chat-new",
        "assistant-close",
        "chat-rows",
        "chat-item",
        "chat-stop",
        "chat-rename",
        "assistant-messages",
        "draft-card",
        "draft-merge",
        "draft-discard",
        "confirm-card",
        "confirm-allow",
        "assistant-undo",
        "assistant-input",
        "assistant-stop",
    ];
    let at: Vec<usize> = order
        .iter()
        .map(|m| {
            h.find(&format!("data-role=\"{m}\""))
                .unwrap_or_else(|| panic!("{m} missing"))
        })
        .collect();
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{order:?} {at:?}");
}

/// G7 L5, LN-38: the new controls have a name and are reached by keyboard. The limit box of
/// a source block (LN-33) and the resume button of a block paused by a dead listener (LN-35)
/// are checked with `assert_controls_named` in their own tests.
#[cfg(test)]
mod g7_tests {
    use super::*;
    use dioxus::prelude::*;

    #[test]
    fn ln_38_the_ceiling_box_of_a_plugin_page_is_named_and_in_tab_order() {
        #[allow(non_snake_case)]
        fn Frame() -> Element {
            rsx! {
                crate::plugins_page::PluginListenView { running: vec!["don-hang".to_owned()], ceiling: 3usize, on_ceiling: |_| {} }
            }
        }
        let mut dom = VirtualDom::new(Frame);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        let at = h
            .find("data-role=\"plugin-ceiling\"")
            .expect("the ceiling box");
        let tag =
            &h[h[..at].rfind("<input").unwrap()..tag_end(&h, h[..at].rfind("<input").unwrap())];
        assert_eq!(
            attr(tag, "tabindex"),
            None,
            "an input is in tab order by itself"
        );
        assert_eq!(attr(tag, "disabled"), None);
        // Named by the row it is in.
        assert_eq!(attr(tag, "aria-labelledby"), Some("cd-n-plugin-ceiling"));
        assert!(
            h.contains("id=\"cd-n-plugin-ceiling\">Số job chạy cùng lúc tối đa</div>"),
            "{h}"
        );
    }
}

/// G8 B3, TB-30 (docs/specs/G8-tab-plugin-nhap-va-hien-thi/tests.md).
#[cfg(test)]
mod g8_tests {
    use super::unnamed_controls;
    use crate::plugin_tab::{State, TabArea};
    use crate::strings::t;
    use ahw_core::plugin_tab::{Action, Choice, InputDecl, InputKind, More, TabBody, TabView};
    use dioxus::prelude::*;

    #[allow(non_snake_case)]
    fn Frame() -> Element {
        let decl = |name: &str, kind: InputKind| InputDecl {
            name: name.into(),
            label: format!("Ô {name}"),
            kind,
            default: String::new(),
            required: false,
        };
        let one = Choice {
            value: "a".into(),
            label: "A".into(),
        };
        let view = TabView {
            body: TabBody::Text("x".into()),
            actions: vec![Action {
                label: "Gửi".into(),
                command: vec!["p".into()],
            }],
            truncated: false,
        };
        let more = More {
            inputs: vec![vec![
                decl("chu", InputKind::Text),
                decl("dai", InputKind::Multiline),
                decl("chon", InputKind::Choice(vec![one])),
                decl("ngay", InputKind::Date),
                decl("tep", InputKind::File),
            ]],
            timeouts: vec![None],
            ..More::default()
        };
        rsx! {
            TabArea {
                title: "Tab P",
                state: State::Ready(view),
                more,
                on_retry: |()| {},
                on_action: |_| {},
                on_run: |_| {},
            }
        }
    }

    #[test]
    fn tb_30_inputs_are_named_and_tab_walks_the_inputs_then_the_button() {
        let mut dom = VirtualDom::new(Frame);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_eq!(unnamed_controls(&h), Vec::<String>::new(), "{h}");
        assert!(
            !h.contains("tabindex=\"1") && !h.contains("tabindex=\"-1"),
            "{h}"
        );
        let at = |what: &str| h.find(what).unwrap_or_else(|| panic!("no {what} in {h}"));
        let order = [
            at("name=\"chu\""),
            at("name=\"dai\""),
            at("name=\"chon\""),
            at("name=\"ngay\""),
            at("data-role=\"plugin-tab-pick\""),
            at("type=\"submit\""),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        // The pick button says which input it is for.
        let pick = &h[h[..order[4]].rfind('<').unwrap()..];
        assert!(pick[..pick.find('>').unwrap()].contains("Ô tep"), "{pick}");
        for key in [
            "plugintab.running",
            "plugintab.none",
            "plugintab.nochoice",
            "plugintab.pick",
            "plugintab.clear",
            "plugintab.nofile",
            "plugintab.err.required",
            "plugintab.err.date",
            "plugintab.err.choice",
        ] {
            assert!(!t(key).is_empty() && t(key) != key, "{key}");
            assert!(!t(key).to_lowercase().contains("khối"), "{key}");
        }
    }

    /// TB-40: a `sections` screen with the four kinds, a row to press, an attached file and inputs.
    #[allow(non_snake_case)]
    fn Sections() -> Element {
        use ahw_core::plugin_tab::{Attachment, ListItem, Message, Section};
        let section = |title: &str, body: TabBody, more: More| Section {
            title: title.into(),
            body,
            actions: vec![],
            more,
        };
        let table = TabBody::Table {
            columns: vec!["Mã".into()],
            rows: vec![vec!["AB-7".into()], vec![String::new()]],
        };
        let rows = More {
            row_ids: vec!["7".into(), "8".into()],
            row_action: Some(vec!["p".into()]),
            ..More::default()
        };
        let thread = TabBody::Thread(vec![Message {
            text: "đã nhận".into(),
            files: vec![Attachment {
                name: "bv.dxf".into(),
                path: Some("C:/don/bv.dxf".into()),
            }],
            ..Message::default()
        }]);
        let mut talk = section("Trao đổi", thread, More::default());
        talk.actions = vec![Action {
            label: "Gửi".into(),
            command: vec!["p".into()],
        }];
        talk.more.inputs = vec![vec![InputDecl {
            name: "noi_dung".into(),
            label: "Nội dung".into(),
            kind: InputKind::Multiline,
            default: String::new(),
            required: true,
        }]];
        talk.more.timeouts = vec![None];
        let item = ListItem {
            title: "một".into(),
            subtitle: String::new(),
        };
        let view = TabView {
            body: TabBody::Sections(vec![
                section("Đơn", table, rows),
                section("Việc", TabBody::List(vec![item]), More::default()),
                section("Ghi chú", TabBody::Text("x".into()), More::default()),
                talk,
            ]),
            actions: vec![],
            truncated: false,
        };
        rsx! {
            TabArea {
                title: "Tab P",
                state: State::Ready(view),
                on_retry: |()| {},
                on_action: |_| {},
                on_run: |_| {},
                on_open: |_| {},
            }
        }
    }

    #[test]
    fn tb_40_every_control_of_a_sections_screen_is_named_and_in_reading_order() {
        let mut dom = VirtualDom::new(Sections);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_eq!(unnamed_controls(&h), Vec::<String>::new(), "{h}");
        assert!(
            !h.contains("tabindex=\"1") && !h.contains("tabindex=\"-1"),
            "{h}"
        );
        let at = |what: &str| h.find(what).unwrap_or_else(|| panic!("no {what} in {h}"));
        let order = [
            at("data-row=\"7\""),
            at("data-row=\"8\""),
            at("data-role=\"plugin-tab-file-open\""),
            at("name=\"noi_dung\""),
            at("type=\"submit\""),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        // A row whose first cell is empty still has a button with a name.
        let second = &h[order[1]..];
        assert!(
            second[..second.find("</button>").unwrap()].ends_with(">8"),
            "{h}"
        );
    }

    /// KH-87: the controls G12 added have names and are reached in the order they are shown.
    #[test]
    fn kh87_the_keep_controls_are_named_and_in_tab_order() {
        use crate::a11y::assert_controls_named;
        use crate::keep_panel::{ConfirmBox, EndForm, KeepPanel};
        use ahw_core::model::{Block, Position};
        use serde_json::json;
        use std::path::PathBuf;

        let block = |kind: &str, config: serde_json::Value| Block {
            id: "b1".into(),
            kind: kind.into(),
            title: String::new(),
            description: String::new(),
            position: Position { x: 0.0, y: 0.0 },
            inputs: vec![],
            outputs: vec![],
            config,
        };
        let dir = tempfile::tempdir().unwrap();
        let doc = json!({ "schema_version": 1, "blocks": [
            { "id": "b1", "kind": "ai", "config": {} }], "wires": [] });
        std::fs::write(dir.path().join("workflow.json"), doc.to_string()).unwrap();
        let conv = json!({ "key": "D-1", "model": "m1", "tools_hash": "", "keep_hours": 8,
                           "updated_ms": 1, "last_job": "J", "turns": [] });
        let path = ahw_core::ai::keep::conversation_path(dir.path(), "b1", "D-1");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, conv.to_string()).unwrap();

        #[component]
        fn All(dir: PathBuf, ai: Block, end: Block) -> Element {
            rsx! {
                KeepPanel { dir: dir.clone(), block: ai, now: 2_u64 }
                ConfirmBox { question: "Xóa mọi hội thoại module này đang giữ?", on_yes: |_| {}, on_no: |_| {} }
                EndForm { dir, block: end, on_config: |_| {} }
                crate::settings_ui::NumberLine { id: "keepwarm", name: "Số hội thoại", value: 5, min: 1, max: None, role: "keepwarm-max-input", on_change: |_| {} }
                crate::models_page::CacheCell { label: "Giá đọc đệm", role: "model-price-cache-read", value: "0.3", on_change: |_| {} }
                crate::models_page::CacheCell { label: "Giá ghi đệm 5 phút", role: "model-price-cache-write-5m", value: "", on_change: |_| {} }
                crate::models_page::CacheCell { label: "Giá ghi đệm 1 giờ", role: "model-price-cache-write-1h", value: "", on_change: |_| {} }
            }
        }
        let props = AllProps {
            dir: dir.path().to_owned(),
            ai: block("ai", json!({})),
            end: block("end_conversation", json!({ "target": "b1", "key": "k" })),
        };
        let mut dom = VirtualDom::new_with_props(All, props);
        dom.rebuild_in_place();
        let html = dioxus_ssr::render(&dom);
        assert_controls_named(&html);
        assert!(
            !html.contains(r#"tabindex="-1""#),
            "a control left out of the Tab order"
        );
        assert!(
            !html.contains(r#"tabindex="1""#) && !html.contains(r#"tabindex="2""#),
            "Tab order is the page order"
        );
        // The order of the controls is the order they are drawn: delete, delete all, confirm...
        let at = |role: &str| {
            html.find(&format!(r#"data-role="{role}""#))
                .unwrap_or_else(|| panic!("{role}"))
        };
        assert!(at("keep-delete") < at("keep-delete-all"));
        assert!(at("keep-delete-all") < at("keep-confirm-yes"));
        assert!(at("keep-confirm-yes") < at("keep-confirm-no"));
        assert!(at("keep-confirm-no") < at("end-target"));
        assert!(at("end-target") < at("end-key"));
    }

    /// KH-88: the words say "module", and what G12 drew uses the colours of the theme and no
    /// fixed width.
    #[test]
    fn kh88_new_words_say_module_and_the_new_classes_follow_the_theme() {
        for (key, text) in crate::strings::STRINGS {
            let mine = [
                "keep.",
                "cost.col_cache",
                "cost.keepwarm",
                "models.price_cache",
                "models.cache_ttl",
                "settings.keepwarm",
                "kind.end_conversation",
            ];
            if mine.iter().any(|m| key.starts_with(m)) {
                assert!(!text.to_lowercase().contains("khối"), "{key}");
            }
        }
        let source = include_str!("keep_panel.rs");
        let production = source.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("style:"), "no inline style");
        let hex = production.split('#').skip(1).any(|rest| {
            let digits: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
            matches!(digits.len(), 3 | 6 | 8) && !rest.starts_with("[")
        });
        assert!(!hex, "a colour that is not a variable of the theme");
        for token in production.split(|c: char| c == '"' || c.is_whitespace()) {
            if let Some(px) = token
                .strip_prefix("w-[")
                .or_else(|| token.strip_prefix("min-w-["))
            {
                let n: String = px.chars().take_while(char::is_ascii_digit).collect();
                assert!(n.parse::<u32>().unwrap_or(0) <= 375, "{token}");
            }
        }
    }
}
