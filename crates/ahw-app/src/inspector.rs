//! Inspector: the panel right of the canvas (G2 V26). It shows the selected block's name,
//! description, type and code, and is resized by dragging its left edge. Its
//! status tab is [`crate::status`] (V28).

use std::path::{Path, PathBuf};

use ahw_core::context::Context;
use ahw_core::model::Block;
use ahw_core::plugins::{PluginManager, disabled_owner};
use ahw_core::registry;
use ahw_core::settings::SettingsStore;
use dioxus::html::InteractionLocation;
use dioxus::prelude::*;
use serde_json::Value;
use std::sync::Arc;

use crate::config_form::{ConfigForm, form_fields};
use crate::manual::{ManualInput, watch_path};
use crate::palette::Group;
use crate::plugins_page::Rev;
use crate::status::StatusTab;
use crate::strings::{kind_label, t};

/// The Inspector width stays within these px, whatever `settings.json` says.
pub const MIN_WIDTH: u32 = 280;
pub const MAX_WIDTH: u32 = 560;
/// Arrow keys on the resize handle move it by this many px.
const KEY_STEP: u32 = 10;

/// The block chosen on the canvas, shared by the canvas and the Inspector.
#[derive(Clone, Copy)]
pub struct Selected(pub Signal<Option<String>>);

pub fn clamp_width(w: f64) -> u32 {
    // Within 280..=560 after the clamp, so the cast cannot lose anything.
    w.round().clamp(f64::from(MIN_WIDTH), f64::from(MAX_WIDTH)) as u32
}

/// Remembers the width in `settings.json`, only when it changes something.
pub fn save_width(store: &SettingsStore, width: u32) {
    let mut next = store.get();
    next.inspector_width = width;
    if next != store.get()
        && let Err(e) = store.save(next)
    {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("settings.json: {e}");
    }
}

/// `dir` is the workflow folder; `width` is the saved width; `on_width` gets
/// the new one when a resize ends. `on_rename` gets (block id, new title); `on_config` gets
/// (block id, the whole new config); `on_delete` gets the block id. `locked` (the workflow runs
/// elsewhere) turns the delete button off.
#[component]
pub fn Inspector(
    dir: PathBuf,
    block: Option<Block>,
    width: u32,
    on_width: EventHandler<u32>,
    on_rename: EventHandler<(String, String)>,
    #[props(default)] on_config: EventHandler<(String, Value)>,
    #[props(default)] on_delete: EventHandler<String>,
    #[props(default)] locked: bool,
    #[props(default)] workflow: String,
) -> Element {
    let ctx = try_use_context::<Context>();
    // A plugin was switched: its blocks come and go, so draw the note again.
    let _ = try_use_context::<Rev>().map(|r| (r.0)());
    let off = block
        .as_ref()
        .zip(ctx.as_ref())
        .and_then(|(b, c)| disabled_owner(c, &b.kind));
    let mut live = use_signal(|| clamp_width(f64::from(width)));
    // Pointer x and width at the start of a drag.
    let mut drag = use_signal(|| None::<(f64, u32)>);
    let mut status_tab = use_signal(|| false);
    let begin = move |e: PointerEvent| drag.set(Some((e.client_coordinates().x, live())));
    let moved = move |e: PointerEvent| {
        if let Some((x0, w0)) = drag() {
            // The panel is on the right, so moving left widens it.
            live.set(clamp_width(f64::from(w0) + x0 - e.client_coordinates().x));
        }
    };
    let end = move |_: PointerEvent| {
        if drag.take().is_some() {
            on_width.call(live());
        }
    };
    let step = move |e: KeyboardEvent| {
        let next = match e.key() {
            Key::ArrowLeft => live() + KEY_STEP,
            Key::ArrowRight => live().saturating_sub(KEY_STEP),
            _ => return,
        };
        let next = clamp_width(f64::from(next));
        live.set(next);
        on_width.call(next);
    };
    let w = live();
    rsx! {
        aside {
            class: "relative mx-3 mb-3 flex max-h-[35vh] max-w-full shrink-0 max-sm:!w-auto flex-col overflow-hidden sm:mx-0 sm:mb-0 sm:my-3 sm:mr-3 sm:max-h-none sm:max-w-[33vw] rounded-lg border border-[var(--border-c)] bg-[var(--surface)] text-sm",
            style: "width:{w}px",
            "aria-label": t("inspector.label"),
            "data-role": "inspector",
            div {
                class: "absolute inset-y-0 left-0 z-10 hidden w-1.5 cursor-col-resize hover:bg-[var(--accent-c)] sm:block",
                style: "touch-action:none",
                role: "separator",
                tabindex: "0",
                "aria-orientation": "vertical",
                "aria-label": t("inspector.resize"),
                "aria-valuemin": "{MIN_WIDTH}",
                "aria-valuemax": "{MAX_WIDTH}",
                "aria-valuenow": "{w}",
                "data-role": "inspector-resizer",
                onpointerdown: begin,
                onkeydown: step,
            }
            // While dragging, this covers the page so the pointer cannot leave the drag.
            if drag().is_some() {
                div {
                    class: "fixed inset-0 z-50 cursor-col-resize",
                    "data-role": "inspector-drag",
                    onpointermove: moved,
                    onpointerup: end,
                    onpointerleave: end,
                }
            }
            div {
                class: "flex min-w-0 items-baseline gap-2 border-b border-[var(--border-c)] px-3 py-2.5",
                "data-role": "inspector-head",
                h2 { class: "shrink-0 font-semibold", {t("inspector.activity")} }
                span { class: "truncate font-mono text-xs text-[var(--text-muted)]", title: "{workflow}",
                    {workflow.as_str()}
                }
            }
            div { class: "min-h-0 flex-1 overflow-y-auto",
                match block {
                    Some(b) => rsx! {
                        {heading(&b)}
                        div { class: "flex border-b border-[var(--border-c)]", role: "tablist",
                            "aria-label": t("inspector.tabs"),
                            {tab(t("inspector.tab_info"), "inspector-tab-info", !status_tab(), move |_| status_tab.set(false))}
                            {tab(t("inspector.tab_status"), "inspector-tab-status", status_tab(), move |_| status_tab.set(true))}
                        }
                        div { role: "tabpanel",
                            if status_tab() {
                                StatusTab { dir: dir.clone(), id: b.id.clone() }
                            } else {
                                {details(&b, on_rename, on_delete, locked)}
                                if b.kind == "manual_input" {
                                    ManualInput { key: "{b.id}", block: b.id.clone() }
                                }
                                if b.kind == "approval" {
                                    crate::approval::ApprovalPanel { key: "{b.id}", dir: dir.clone(), block: b.id.clone() }
                                }
                                if b.kind == "folder_watch" {
                                    {watch_path(&b.config)}
                                }
                                if let Some(plugin) = off {
                                    PluginOff { key: "{b.id}", plugin }
                                }
                                if b.kind == "run_workflow" {
                                    {call_form(&dir, &b, on_config)}
                                } else {
                                    {config_form(ctx.as_ref(), &b, on_config)}
                                }
                                if b.kind == "ai" {
                                    crate::keep_panel::KeepPanel { key: "{b.id}", dir: dir.clone(), block: b.clone() }
                                }
                                if b.kind == "end_conversation" {
                                    crate::keep_panel::EndForm { key: "{b.id}", dir: dir.clone(), block: b.clone(), on_config }
                                }
                            }
                        }
                    },
                    None => rsx! {
                        p { class: "p-3 text-[var(--text-muted)]", "data-role": "inspector-empty",
                            {t("inspector.empty")}
                        }
                    },
                }
            }
        }
    }
}

/// The note under a block of a plugin that is switched off, with the button that switches it on.
#[component]
fn PluginOff(plugin: String) -> Element {
    let manager = try_use_context::<Arc<PluginManager>>();
    let rev = try_use_context::<Rev>();
    let mut error = use_signal(|| None::<String>);
    let id = plugin.clone();
    rsx! {
        div {
            class: "flex flex-col items-start gap-2 border-t border-[var(--border-c)] p-3",
            role: "note",
            "data-role": "inspector-plugin-off",
            p { class: "break-words text-[var(--warn)]",
                {t("inspector.plugin_word")} " `" {plugin.as_str()} "` " {t("inspector.plugin_off")}
            }
            button {
                class: "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                r#type: "button",
                "data-role": "inspector-plugin-on",
                onclick: move |_| {
                    let done = match &manager {
                        Some(m) => m.set_enabled(&id, true).map_err(|e| e.to_string()),
                        None => Err(t("plugins.no_manager").to_owned()),
                    };
                    match done {
                        Ok(()) => {
                            if let Some(r) = rev {
                                r.bump();
                            }
                        }
                        Err(e) => error.set(Some(e)),
                    }
                },
                {t("plugins.switch")}
            }
            if let Some(e) = error() {
                p { class: "break-words text-[var(--err)]", role: "alert", {e} }
            }
        }
    }
}

/// The config form of `b`, from its registered type; nothing for a block with no config.
/// The panel of a `run_workflow` module: its own boxes in place of the plain config form.
fn call_form(dir: &Path, b: &Block, on_config: EventHandler<(String, Value)>) -> Element {
    let id = b.id.clone();
    rsx! {
        crate::call_panel::CallPanel {
            key: "{b.id}",
            dir: dir.to_owned(),
            config: b.config.clone(),
            on_config: move |config| on_config.call((id.clone(), config)),
        }
    }
}

fn config_form(
    ctx: Option<&Context>,
    b: &Block,
    on_config: EventHandler<(String, Value)>,
) -> Element {
    let ty = ctx.and_then(|c| registry::get(c, &b.kind));
    let mut fields = form_fields(ty.as_deref(), &b.config);
    if b.kind == "end_conversation" {
        return rsx! {};
    }
    if ty.is_some()
        && matches!(b.kind.as_str(), "ai" | "process")
        && !fields.iter().any(|f| f.key == "retry")
    {
        fields.push(registry::retry_field());
    }
    // The key of a kept conversation may be empty, so it is not in the type's defaults (G12).
    if ty.is_some() && b.kind == "ai" && !fields.iter().any(|f| f.key == "keep_key") {
        fields.push(registry::keep_key_field());
    }
    if fields.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "border-t border-[var(--border-c)] p-3",
            ConfigForm { key: "{b.id}", block_id: b.id.clone(), fields, config: b.config.clone(), on_config }
        }
    }
}

/// The group chip in the palette colour of the block's group, then the block's name.
fn heading(b: &Block) -> Element {
    // As the card shows it: a plugin's source block is an input (G7 item 28).
    let group = Group::shown(&b.kind);
    let name = if b.title.is_empty() {
        kind_label(&b.kind)
    } else {
        b.title.clone()
    };
    rsx! {
        div { class: "flex min-w-0 flex-col items-start gap-1.5 px-3 pt-3",
            span {
                class: "rounded border border-[var(--group)] px-1.5 py-0.5 text-[10px] font-semibold tracking-wide text-[var(--group)]",
                style: "--group:{group.color()}",
                "data-role": "inspector-group",
                {group.label().to_uppercase()}
            }
            h3 { class: "w-full truncate text-sm font-semibold", title: "{name}", "data-role": "inspector-name", {name.as_str()} }
        }
    }
}

fn tab(label: &str, role: &str, on: bool, pick: impl FnMut(MouseEvent) + 'static) -> Element {
    let class = if on {
        "border-b-2 border-[var(--accent-c)] px-3 py-2 font-semibold hover:bg-[var(--hover-bg)]"
    } else {
        "border-b-2 border-transparent px-3 py-2 text-[var(--text-muted)] hover:bg-[var(--hover-bg)]"
    };
    rsx! {
        button {
            class,
            r#type: "button",
            role: "tab",
            "aria-selected": "{on}",
            "data-role": role,
            onclick: pick,
            {label}
        }
    }
}

fn details(
    b: &Block,
    on_rename: EventHandler<(String, String)>,
    on_delete: EventHandler<String>,
    locked: bool,
) -> Element {
    let (id, old) = (b.id.clone(), b.title.clone());
    let gone = b.id.clone();
    let field = "text-xs font-semibold text-[var(--text-muted)]";
    let input = "w-full rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-2 py-1 text-[var(--text)] placeholder:text-[var(--text-muted)]";
    rsx! {
        div {
            key: "{b.id}",
            class: "flex flex-col gap-3 p-3",
            "data-role": "inspector-block",
            label { class: "flex flex-col gap-1",
                span { class: field, {t("inspector.title")} }
                input {
                    class: input,
                    r#type: "text",
                    "data-role": "inspector-title",
                    value: "{b.title}",
                    placeholder: kind_label(&b.kind),
                    onchange: move |e| {
                        let title = e.value().trim().to_owned();
                        if title != old {
                            on_rename.call((id.clone(), title));
                        }
                    },
                }
            }
            dl { class: "flex flex-col gap-1",
                dt { class: field, {t("inspector.description")} }
                if b.description.is_empty() {
                    dd { class: "text-[var(--text-muted)]", "data-role": "inspector-description",
                        {t("inspector.no_description")}
                    }
                } else {
                    dd { class: "whitespace-pre-wrap break-words", "data-role": "inspector-description",
                        {b.description.as_str()}
                    }
                }
            }
            dl { class: "flex flex-col gap-1",
                dt { class: field, {t("inspector.kind")} }
                dd { "data-role": "inspector-kind", {kind_label(&b.kind)} }
            }
            label { class: "flex flex-col gap-1",
                span { class: field, {t("inspector.id")} }
                input {
                    class: "w-full rounded border border-[var(--border-c)] bg-[var(--surface-2)] px-2 py-1 font-mono text-[var(--text)]",
                    r#type: "text",
                    readonly: true,
                    "data-role": "inspector-id",
                    value: "{b.id}",
                }
            }
            button {
                class: "self-start rounded border border-[var(--err)] px-3 py-1.5 text-[var(--err)] hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50",
                r#type: "button",
                disabled: locked,
                "data-role": "inspector-delete",
                onclick: move |_| on_delete.call(gone.clone()),
                {t("inspector.delete")}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::model::Workflow;

    fn block(title: &str, description: &str) -> Block {
        let wf = Workflow::from_json(&format!(
            r#"{{"schema_version":1,"blocks":[{{"id":"process-1","kind":"process",
            "title":"{title}","description":"{description}"}}]}}"#
        ))
        .unwrap();
        wf.blocks[0].clone()
    }

    #[component]
    fn Page(block: Option<Block>, width: u32) -> Element {
        rsx! { Inspector { dir: PathBuf::new(), block, width, on_width: |_| {}, on_rename: |_| {}, on_config: |_| {} } }
    }

    fn html(block: Option<Block>, width: u32) -> String {
        let mut dom = VirtualDom::new_with_props(Page, PageProps { block, width });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[component]
    fn Locked(block: Block, locked: bool) -> Element {
        rsx! {
            Inspector {
                dir: PathBuf::new(),
                block,
                width: 360,
                on_width: |_| {},
                on_rename: |_| {},
                locked,
            }
        }
    }

    fn of_kind(kind: &str, config: &str) -> Block {
        let wf = Workflow::from_json(&format!(
            r#"{{"schema_version":1,"blocks":[{{"id":"b","kind":"{kind}","config":{config}}}]}}"#
        ))
        .unwrap();
        wf.blocks[0].clone()
    }

    #[test]
    fn v32_the_inspector_shows_the_manual_form_and_the_watched_folder_on_their_blocks() {
        let h = html(Some(of_kind("manual_input", "{}")), 360);
        assert!(h.contains("data-role=\"manual-input\"") && !h.contains("watch-path"));

        let h = html(Some(of_kind("folder_watch", r#"{"path":"D:/vao"}"#)), 360);
        assert!(
            h.contains("data-role=\"watch-path\"") && h.contains("D:/vao"),
            "{h}"
        );
        assert!(!h.contains("manual-input"));

        let h = html(Some(block("", "")), 360);
        assert!(!h.contains("manual-input") && !h.contains("watch-path"));
    }

    #[test]
    fn v22_04_and_05_the_delete_button_is_there_and_off_while_locked_elsewhere() {
        let render = |locked| {
            let mut dom = VirtualDom::new_with_props(
                Locked,
                LockedProps {
                    block: block("", ""),
                    locked,
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let open = render(false);
        let button = tag(&open, "inspector-delete");
        assert!(
            button.contains("type=\"button\"") && !button.contains(" disabled="),
            "{button}"
        );
        assert!(open.contains(t("inspector.delete")));
        let locked = render(true);
        let off = tag(&locked, "inspector-delete");
        assert!(off.contains(" disabled="), "{off}");
    }

    /// The opening tag of the element carrying `data-role="<role>"`.
    fn tag<'a>(html: &'a str, role: &str) -> &'a str {
        let at = html
            .find(&format!("data-role=\"{role}\""))
            .unwrap_or_else(|| panic!("no {role}"));
        let start = html[..at].rfind('<').unwrap();
        &html[start..at + html[at..].find('>').unwrap()]
    }

    #[test]
    fn v39_01_every_control_of_the_inspector_has_a_name() {
        for block in [None, Some(block("Gộp ảnh", "Ghép các ảnh"))] {
            crate::a11y::assert_controls_named(&html(block, 360));
        }
    }

    #[test]
    fn v26_01_a_selected_block_shows_title_description_type_and_a_read_only_code() {
        let h = html(Some(block("Gộp ảnh", "Ghép các ảnh")), 360);
        assert!(tag(&h, "inspector-title").contains("value=\"Gộp ảnh\""));
        assert!(!tag(&h, "inspector-title").contains("readonly"));
        assert!(h.contains(">Ghép các ảnh<"), "description");
        assert!(h.contains(&format!(">{}<", kind_label("process"))), "type");
        let id = tag(&h, "inspector-id");
        assert!(id.contains("value=\"process-1\"") && id.contains("readonly"));
        assert!(!h.contains("data-role=\"inspector-empty\""));
        for key in [
            "inspector.title",
            "inspector.description",
            "inspector.kind",
            "inspector.id",
        ] {
            assert!(h.contains(t(key)), "{key}");
        }
    }

    #[test]
    fn v26_01_a_block_without_title_or_description_says_so() {
        let h = html(Some(block("", "")), 360);
        assert!(tag(&h, "inspector-title").contains("value=\"\""));
        assert!(
            tag(&h, "inspector-title")
                .contains(&format!("placeholder=\"{}\"", kind_label("process")))
        );
        assert!(h.contains(t("inspector.no_description")));
    }

    #[test]
    fn v26_03_the_width_is_kept_between_280_and_560() {
        for (asked, want) in [
            (0.0, 280),
            (279.4, 280),
            (280.0, 280),
            (400.0, 400),
            (560.0, 560),
            (561.0, 560),
            (9999.0, 560),
        ] {
            assert_eq!(clamp_width(asked), want, "{asked}");
        }
        // A saved width outside the limits is brought back on opening.
        for (saved, want) in [(100, 280), (360, 360), (9999, 560)] {
            let h = html(None, saved);
            assert!(h.contains(&format!("width:{want}px")), "{saved}");
            assert!(h.contains(&format!("aria-valuenow=\"{want}\"")), "{saved}");
        }
        let h = html(None, 360);
        let handle = tag(&h, "inspector-resizer");
        assert!(handle.contains("role=\"separator\"") && handle.contains("tabindex=\"0\""));
        assert!(
            handle.contains("aria-valuemin=\"280\"") && handle.contains("aria-valuemax=\"560\"")
        );
    }

    #[test]
    fn v26_03_the_width_comes_back_after_the_app_is_reopened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (store, _) = SettingsStore::open(&path);
        assert_eq!(store.get().inspector_width, 360, "default");
        save_width(&store, 480);
        let (again, err) = SettingsStore::open(&path);
        assert!(err.is_none());
        assert_eq!(again.get().inspector_width, 480);
        // Saving the same width again writes nothing.
        let before = std::fs::metadata(&path).unwrap().modified().unwrap();
        save_width(&again, 480);
        assert_eq!(
            std::fs::metadata(&path).unwrap().modified().unwrap(),
            before
        );
    }

    #[test]
    fn v28_a_selected_block_has_info_and_status_tabs_info_first() {
        let h = html(Some(block("", "")), 360);
        assert!(h.contains("role=\"tablist\"") && h.contains("role=\"tabpanel\""));
        assert!(tag(&h, "inspector-tab-info").contains("aria-selected=\"true\""));
        assert!(tag(&h, "inspector-tab-status").contains("aria-selected=\"false\""));
        assert!(h.contains(t("inspector.tab_status")));
        assert!(!html(None, 360).contains("role=\"tablist\""));
    }

    #[component]
    fn WithTypes(block: Block) -> Element {
        use_context_provider(|| {
            let ctx = Context::new();
            // Leaked on purpose: the types stay registered for this one render.
            std::mem::forget(registry::register_builtins(&ctx).unwrap());
            ctx
        });
        rsx! { Inspector { dir: PathBuf::new(), block: Some(block), width: 360, on_width: |_| {}, on_rename: |_| {}, on_config: |_| {} } }
    }

    #[test]
    fn v27_the_info_tab_ends_with_the_config_form_of_the_block_type() {
        let wf = ahw_core::model::Workflow::from_json(
            r#"{"schema_version":1,"blocks":[{"id":"if-1","kind":"if","config":{"expr":""}}]}"#,
        )
        .unwrap();
        let mut dom = VirtualDom::new_with_props(
            WithTypes,
            WithTypesProps {
                block: wf.blocks[0].clone(),
            },
        );
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-role=\"config-form\"") && h.contains("data-key=\"expr\""));
        // `expr` is required and empty, so it is marked.
        assert!(h.contains(t("config.required")));
        // Without a registered type the block's own keys still make a form.
        assert!(!html(Some(block("", "")), 360).contains("config-form"));
    }

    #[component]
    fn Named(block: Option<Block>) -> Element {
        rsx! { Inspector { dir: PathBuf::new(), workflow: "Alpha", block, width: 360, on_width: |_| {}, on_rename: |_| {} } }
    }

    fn named(block: Option<Block>) -> String {
        let mut dom = VirtualDom::new_with_props(Named, NamedProps { block });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn h05_the_inspector_is_a_frame_headed_block_activity_with_the_workflow_name() {
        let h = named(None);
        let frame = tag(&h, "inspector");
        for class in [
            "rounded-lg",
            "border-[var(--border-c)]",
            "bg-[var(--surface)]",
        ] {
            assert!(frame.contains(class), "{class}: {frame}");
        }
        let at = h.find("data-role=\"inspector-head\"").unwrap();
        let head = &h[at..];
        let head = &head[..head.find("</div>").unwrap()];
        assert!(head.contains(t("inspector.activity")), "{head}");
        assert!(
            head.contains("font-mono") && head.contains(">Alpha<"),
            "{head}"
        );
        assert!(h.contains(t("inspector.empty")), "the hint stays");
        crate::a11y::assert_controls_named(&h);
    }

    #[test]
    fn h06_a_selected_block_shows_its_group_chip_in_the_group_colour_and_its_name() {
        for (kind, group) in [
            ("process", Group::Tool),
            ("manual_input", Group::Input),
            ("if", Group::Flow),
            ("write_files", Group::Output),
        ] {
            let h = named(Some(of_kind(kind, "{}")));
            let chip = tag(&h, "inspector-group");
            assert!(chip.contains(group.color()), "{kind}: {chip}");
            assert!(
                h.contains(&format!(">{}<", group.label().to_uppercase())),
                "{kind}"
            );
            let name = tag(&h, "inspector-name");
            assert!(name.contains("<h3"), "{name}");
            assert!(h.contains(&format!(">{}<", kind_label(kind))), "{kind}");
        }
        let h = named(Some(block("Gộp ảnh", "")));
        assert!(h.contains(">Gộp ảnh<"), "the title wins over the type");
        assert!(!named(None).contains("inspector-group"));
    }

    /// A 375px window: the Inspector sits under the board and may not be wider than it; the
    /// side-by-side look starts at `sm`.
    #[test]
    fn narrow_window_stacks_the_inspector_under_the_board() {
        let h = html(None, 360);
        let aside = &h[h.find("<aside").unwrap()..];
        let aside = &aside[..aside.find('>').unwrap()];
        let class = |c: &str| aside.split(['"', ' ']).any(|x| x == c);
        assert!(class("max-w-full") && class("sm:max-w-[33vw]"), "{aside}");
        assert!(
            !class("max-w-[33vw]") && !class("my-3") && !class("mr-3"),
            "{aside}"
        );
        assert!(
            h.contains("hidden w-1.5"),
            "the resize handle needs a side-by-side layout"
        );
    }

    /// G2c-7: the name and the id boxes keep the theme's text and placeholder colours (4.5:1 in
    /// both themes, see `a11y`), so a light-theme box does not read as switched off.
    #[test]
    fn g2c7_the_name_and_id_boxes_set_their_text_and_placeholder_colours() {
        let h = html(Some(block("", "")), 360);
        for role in ["inspector-title", "inspector-id"] {
            let at = h.find(&format!("data-role=\"{role}\"")).unwrap();
            let tag = &h[h[..at].rfind('<').unwrap()..at];
            let class = |c: &str| tag.split(['"', ' ']).any(|x| x == c);
            assert!(class("text-[var(--text)]"), "{role}: {tag}");
            // Almost white in the light theme (`--bg` there is a grey that reads as disabled);
            // the same colour as `--bg` in the dark one.
            assert!(class("bg-[var(--surface-2)]"), "{role}: {tag}");
            // Only the name box can show a placeholder (the block type's label).
            assert!(
                role == "inspector-id" || class("placeholder:text-[var(--text-muted)]"),
                "{role}: {tag}"
            );
        }
    }

    #[test]
    fn v26_04_nothing_selected_shows_the_hint_and_no_fields() {
        let h = html(None, 360);
        assert!(tag(&h, "inspector-empty").contains("<p"));
        assert!(h.contains(t("inspector.empty")));
        assert!(
            !h.contains("data-role=\"inspector-title\"")
                && !h.contains("data-role=\"inspector-id\"")
        );
    }

    #[component]
    fn WithAi(block: Block, models: String) -> Element {
        use_context_provider(|| {
            let ctx = Context::new();
            // Leaked on purpose: the types stay registered for this one render.
            std::mem::forget(registry::register_builtins(&ctx).unwrap());
            std::mem::forget(registry::register_ai(&ctx).unwrap());
            std::mem::forget(ahw_core::ai::models::provide(
                &ctx,
                std::path::Path::new(&models),
            ));
            ctx
        });
        rsx! { Inspector { dir: PathBuf::new(), block: Some(block), width: 360, on_width: |_| {}, on_rename: |_| {}, on_config: |_| {} } }
    }

    /// A-24: the form of an `ai` block is made from its config description: a model list, the
    /// lists of skills and tools; a `cli` model switches the last two off with a note.
    #[test]
    fn a24_01_the_ai_form_picks_a_model_and_a_cli_model_switches_skills_and_tools_off() {
        use ahw_core::ai::models::{ModelDef, ModelKind, Models};
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("models.json");
        for (id, name, kind) in [
            ("m1", "Claude Sonnet", ModelKind::OpenAi),
            ("c1", "Claude CLI", ModelKind::Cli),
        ] {
            let def = ModelDef {
                id: id.into(),
                name: name.into(),
                kind,
                model_id: "x".into(),
                endpoint: String::new(),
                key_env: String::new(),
                price_in: 0.0,
                price_out: 0.0,
                context_tokens: 1000,
                max_parallel: 1,
            };
            ahw_core::command::add_model(&Models::open(&path), def).unwrap();
        }
        let render = |model: &str| {
            let wf = ahw_core::model::Workflow::from_json(&format!(
                r#"{{"schema_version":1,"blocks":[{{"id":"b","kind":"ai","config":{{"model":"{model}","prompt":"p","skills":["s1"],"tools":["t1"]}}}}]}}"#
            ))
            .unwrap();
            let mut dom = VirtualDom::new_with_props(
                WithAi,
                WithAiProps {
                    block: wf.blocks[0].clone(),
                    models: path.to_string_lossy().into_owned(),
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let field = |h: &str, key: &str| {
            let at = h
                .find(&format!("data-key=\"{key}\""))
                .unwrap_or_else(|| panic!("no {key}"));
            let end = h[at..]
                .find("data-role=\"config-field\"")
                .map_or(h.len(), |n| at + n);
            h[at..end].to_owned()
        };

        let h = render("m1");
        let model = field(&h, "model");
        assert!(
            model.contains("<select")
                && model.contains("Claude Sonnet")
                && model.contains("Claude CLI")
        );
        assert!(model.contains("selected"));
        for key in ["skills", "tools"] {
            assert!(!field(&h, key).contains(" disabled="), "{key}");
        }
        assert!(!h.contains(t("config.cli_note")));

        let h = render("c1");
        for key in ["skills", "tools"] {
            assert!(field(&h, key).contains(" disabled="), "{key}");
        }
        assert!(h.contains(t("config.cli_note")));
        assert!(!field(&h, "model").contains(" disabled="));
    }
    /// A data folder with plugin `echo` (block `stamp`), and the Inspector on a `stamp` block.
    #[derive(Clone)]
    struct Rig {
        ctx: Context,
        manager: Arc<PluginManager>,
        _data: Arc<tempfile::TempDir>,
    }

    impl PartialEq for Rig {
        fn eq(&self, _: &Self) -> bool {
            true
        }
    }

    fn rig() -> Rig {
        let data = tempfile::tempdir().unwrap();
        let dir = data.path().join("plugins").join("echo");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("plugin.toml"),
            "[[block]]\nkind = \"stamp\"\ncommand = [\"stamp.exe\"]\n",
        )
        .unwrap();
        let ctx = Context::new();
        let manager = Arc::new(PluginManager::new(ctx.clone(), data.path()));
        Rig {
            ctx,
            manager,
            _data: Arc::new(data),
        }
    }

    #[component]
    fn OnPlugin(rig: Rig, kind: String) -> Element {
        use_context_provider(|| rig.ctx.clone());
        use_context_provider(|| rig.manager.clone());
        rsx! { Inspector { dir: PathBuf::new(), block: Some(of_kind(&kind, "{}")), width: 360, on_width: |_| {}, on_rename: |_| {}, on_config: |_| {} } }
    }

    fn on_plugin(rig: &Rig, kind: &str) -> String {
        let mut dom = VirtualDom::new_with_props(
            OnPlugin,
            OnPluginProps {
                rig: rig.clone(),
                kind: kind.to_owned(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// PL-24: a block of a plugin that is off says so and offers to switch the plugin on; a block
    /// of a plugin that is on, and a built-in block, show no such note.
    #[test]
    fn pl24_a_block_of_a_switched_off_plugin_says_so_with_a_button_to_switch_it_on() {
        let rig = rig();
        assert!(!on_plugin(&rig, "stamp").contains("inspector-plugin-off"));
        rig.manager.set_enabled("echo", false).unwrap();
        let h = on_plugin(&rig, "stamp");
        assert!(h.contains("data-role=\"inspector-plugin-off\""), "{h}");
        assert!(h.contains("Plugin `echo` đã tắt"), "{h}");
        let button = &h[h.find("data-role=\"inspector-plugin-on\"").expect("button")..];
        assert!(button.contains("Bật plugin"), "{h}");
        crate::a11y::assert_controls_named(&h);
        assert!(!on_plugin(&rig, "process").contains("inspector-plugin-off"));
        // Switched on again, the block is as any other.
        rig.manager.set_enabled("echo", true).unwrap();
        assert!(!on_plugin(&rig, "stamp").contains("inspector-plugin-off"));
    }

    #[test]
    fn f2_ai_and_process_inspectors_show_retry_number_field_with_default_zero() {
        use ahw_core::command::{Command, Editor};
        use ahw_core::model::Position;
        use ahw_core::types::PortTypes;
        use serde_json::json;

        let render_kind = |kind: &str, config: &str| {
            let wf = Workflow::from_json(&format!(
                r#"{{"schema_version":1,"blocks":[{{"id":"b-1","kind":"{kind}","config":{config}}}]}}"#
            ))
            .unwrap();
            let tmp = tempfile::tempdir().unwrap();
            let path = tmp.path().join("models.json");
            let mut dom = VirtualDom::new_with_props(
                WithAi,
                WithAiProps {
                    block: wf.blocks[0].clone(),
                    models: path.to_string_lossy().into_owned(),
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let field = |h: &str, key: &str| {
            let at = h
                .find(&format!("data-key=\"{key}\""))
                .unwrap_or_else(|| panic!("no {key}"));
            let rest = &h[at..];
            let end = rest[1..]
                .find("data-role=\"config-field\"")
                .map_or(rest.len(), |n| n + 1);
            rest[..end].to_owned()
        };

        // Old workflow blocks without `retry` show `retry` as a number box defaulting to `0`.
        for (kind, cfg) in [
            ("ai", r#"{"model":"","prompt":"hi"}"#),
            ("process", r#"{"command":"echo","timeout_s":600,"env":{}}"#),
        ] {
            let h = render_kind(kind, cfg);
            let retry = field(&h, "retry");
            assert!(retry.contains("type=\"number\""), "{kind}: {retry}");
            assert!(retry.contains("value=\"0\""), "{kind}: {retry}");
            assert!(retry.contains("Số lần thử lại"), "{kind}: {retry}");
            crate::a11y::assert_controls_named(&h);

            let custom = if kind == "ai" {
                r#"{"model":"","prompt":"hi","retry":3}"#
            } else {
                r#"{"command":"echo","timeout_s":600,"env":{},"retry":3}"#
            };
            let h_custom = render_kind(kind, custom);
            let retry_custom = field(&h_custom, "retry");
            assert!(
                retry_custom.contains("value=\"3\""),
                "{kind}: {retry_custom}"
            );
        }

        // Committing the `retry` field writes `retry` into workflow.json for both kinds.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("workflow.json"),
            r#"{"schema_version":1,"blocks":[]}"#,
        )
        .unwrap();
        let ctx = Context::new();
        let _b = registry::register_builtins(&ctx).unwrap();
        let _ai = registry::register_ai(&ctx).unwrap();
        let mut ed = Editor::open(tmp.path(), ctx.clone(), PortTypes::default()).unwrap();
        for kind in ["ai", "process"] {
            ed.apply(Command::AddBlock {
                kind: kind.to_owned(),
                position: Position::default(),
            })
            .unwrap();
            let block = ed.workflow().blocks.last().unwrap().clone();
            let ty = registry::get(&ctx, kind).unwrap();
            let mut fields = form_fields(Some(&ty), &block.config);
            if !fields.iter().any(|f| f.key == "retry") {
                fields.push(registry::retry_field());
            }
            let retry_field = fields.into_iter().find(|f| f.key == "retry").unwrap();
            let parsed = crate::config_form::parse_text(&retry_field, "2", false).unwrap();
            let next = crate::config_form::with_key(&block.config, "retry", parsed);
            ed.apply(Command::SetBlockConfig {
                id: block.id,
                config: next,
            })
            .unwrap();
        }
        let wf = Workflow::from_json(
            &std::fs::read_to_string(tmp.path().join("workflow.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(wf.blocks[0].config["retry"], json!(2));
        assert_eq!(wf.blocks[1].config["retry"], json!(2));
    }
}

#[cfg(test)]
mod g12_tests {
    use super::*;
    use serde_json::json;

    #[component]
    fn Form(config: Value) -> Element {
        use_context_provider(|| {
            let ctx = Context::new();
            std::mem::forget(registry::register_builtins(&ctx).unwrap());
            std::mem::forget(registry::register_ai(&ctx).unwrap());
            ctx
        });
        let block = Block {
            id: "ai1".into(),
            kind: "ai".into(),
            title: String::new(),
            description: String::new(),
            position: ahw_core::model::Position { x: 0.0, y: 0.0 },
            inputs: vec![],
            outputs: vec![],
            config,
        };
        rsx! { Inspector { dir: PathBuf::new(), block: Some(block), width: 360, on_width: |_| {}, on_rename: |_| {}, on_config: |_| {} } }
    }

    fn render(config: Value) -> String {
        let mut dom = VirtualDom::new_with_props(Form, FormProps { config });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The text of the field `key` of the form: from its `data-key` to the next field.
    fn field(h: &str, key: &str) -> String {
        let at = h
            .find(&format!("data-key=\"{key}\""))
            .unwrap_or_else(|| panic!("no {key}"));
        let end = h[at + 1..]
            .find("data-role=\"config-field\"")
            .map_or(h.len(), |n| at + 1 + n);
        h[at..end].to_owned()
    }

    const CELLS: [&str; 5] = [
        "keep_key",
        "keep_hours",
        "keepwarm",
        "keepwarm_cap_usd",
        "keepwarm_breakeven",
    ];

    /// KH-81: the cells of the keep part of an `ai` module, with their words.
    #[test]
    fn kh81_the_ai_module_has_the_six_cells_of_keeping() {
        let base = json!({ "model": "", "prompt": "p" });
        let off = render(base.clone());
        for (key, label) in [
            ("keep", "Giữ hội thoại"),
            ("keep_key", "Khóa hội thoại"),
            ("keep_hours", "Giữ trong (giờ)"),
            ("keepwarm", "Giữ ấm"),
            ("keepwarm_cap_usd", "Trần chi phí ping (USD)"),
            (
                "keepwarm_breakeven",
                "Dừng khi giữ ấm không còn rẻ hơn ghi lại",
            ),
        ] {
            let f = field(&off, key);
            assert!(f.contains(label), "{key}: {f}");
        }
        assert!(field(&off, "keep_key").contains(
            "Job có cùng khóa nối tiếp hội thoại của nhau. Để trống thì mỗi job bắt đầu từ đầu."
        ));
        let hours = field(&off, "keep_hours");
        assert!(
            hours.contains("min=\"1\"") && hours.contains("max=\"72\""),
            "{hours}"
        );
        assert!(!field(&off, "keep").contains("disabled="));
        for key in CELLS {
            assert!(
                field(&off, key).contains("disabled="),
                "{key} is off while keeping is"
            );
        }
        let mut on = base;
        on["keep"] = json!(true);
        let on = render(on);
        for key in CELLS {
            assert!(!field(&on, key).contains("disabled="), "{key}");
        }
    }
}
