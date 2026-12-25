//! G14 v2 A5, items 10 and 11: the row of quick-filter tags under the toolbar of the Orders tab. A tag is a
//! set of values of one column, so choosing one ticks them in Filters, and ticking them there lights the
//! tag. The counts come from the plugin (`tab tag`, one grouped query), by view only.

use std::collections::BTreeMap;
use std::rc::Rc;

use ahw_core::plugin_bang::Query;
use ahw_core::plugin_tab::Rgb;
use ahw_core::plugin_tim::{ALL_TAG, CreateErr, Side, Tag, TagOp, Tags, reorder};
use dioxus::prelude::*;
use tokio::sync::broadcast::error::RecvError;

use crate::listbox::{Opt, Point, PopList};
use crate::plugin_tab::{SideRun, refusal};
use crate::strings::t;

const RENAME: &str = "\u{1}rename";
const HIDE: &str = "\u{1}hide";
const RESTORE: &str = "\u{1}restore";

fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// The tint of a tag: the border, the fill and the text from its own colour, over the theme.
fn tint(color: Option<Rgb>) -> String {
    let c = color.map_or_else(|| "#9E9E9E".to_owned(), hex);
    format!(
        "--tag:{c};border-color:color-mix(in srgb,var(--tag) 55%,transparent);background:color-mix(in srgb,var(--tag) 16%,transparent);color:color-mix(in srgb,var(--tag) 55%,var(--text))"
    )
}

/// What a tag shows at its right: "…" while the plugin counts, "–" when it could not.
pub fn count_text(tags: &Tags, fresh: bool, name: &str) -> String {
    if !fresh {
        return "…".into();
    }
    match tags.counts.get(name) {
        Some(Some(n)) => n.to_string(),
        _ => "–".into(),
    }
}

#[derive(Clone, PartialEq)]
enum Dialog {
    Create(Query),
    Edit(String),
    /// Deleting a tag the user made: it cannot be got back.
    Delete(String),
    /// "Khôi phục tag mặc định" also takes back the names and colours the user changed.
    Restore,
}

/// Tab moves the focus round the buttons and the box of the dialog, not out of it.
const TRAP: &str = "(()=>{const d=document.querySelector('[data-role=orders-tag-dialog]');if(!d)return;const f=[...d.querySelectorAll('input,button:not([disabled])')];const i=f.indexOf(document.activeElement);const n=f[(i+(__SHIFT__?-1:1)+f.length)%f.length];if(n)n.focus();})()";

/// The box that asks for a name and one of the colours of the palette.
#[component]
fn TagDialog(
    title: String,
    initial: String,
    color: String,
    palette: Vec<Rgb>,
    /// With a message the box only asks to confirm (no name, no colours).
    #[props(default)]
    message: String,
    /// Why the plugin refused; the box stays with what was typed.
    #[props(default)]
    error: String,
    on_save: EventHandler<(String, String)>,
    on_cancel: EventHandler<()>,
) -> Element {
    let mut name = use_signal(|| initial.clone());
    let mut picked = use_signal(|| color.clone());
    // A click closes the box only when it began on the backdrop too (a drag out of the box does not).
    let mut bg_down = use_signal(|| false);
    let confirm = !message.is_empty();
    let ok = confirm || (!name().trim().is_empty() && name().trim().chars().count() <= 40);
    rsx! {
        div {
            class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4",
            onmousedown: move |_| bg_down.set(true),
            onclick: move |_| {
                if bg_down() {
                    on_cancel.call(());
                }
                bg_down.set(false);
            },
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    on_cancel.call(());
                } else if e.key() == Key::Tab {
                    e.prevent_default();
                    let shift = e.modifiers().contains(Modifiers::SHIFT);
                    let _ = document::eval(&TRAP.replace("__SHIFT__", &shift.to_string()));
                }
            },
            form {
                class: "flex w-full max-w-sm flex-col gap-3 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-4 shadow-lg",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title.clone(),
                "data-role": "orders-tag-dialog",
                onmousedown: move |e| e.stop_propagation(),
                onclick: move |e| e.stop_propagation(),
                onsubmit: move |e| {
                    e.prevent_default();
                    if ok {
                        on_save.call((name().trim().to_owned(), picked()));
                    }
                },
                h3 { class: "text-base font-semibold", {title.clone()} }
                if confirm {
                    p { class: "text-sm", "data-role": "orders-tag-confirm", {message.clone()} }
                }
                if !error.is_empty() {
                    p { class: "text-sm text-[var(--err)]", role: "alert", "data-role": "orders-tag-error", {error.clone()} }
                }
                if !confirm {
                input {
                    r#type: "text",
                    class: "h-9 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2 text-sm outline-none focus:border-[var(--accent-c)]",
                    "aria-label": t("orders.tag_name"),
                    placeholder: t("orders.tag_name"),
                    maxlength: "40",
                    value: name(),
                    "data-role": "orders-tag-name",
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    oninput: move |e| name.set(e.value()),
                }
                div { class: "flex flex-wrap gap-2", role: "radiogroup", "aria-label": t("orders.tag_color"),
                    for c in palette.iter().copied() {
                        button {
                            key: "{hex(c)}",
                            r#type: "button",
                            role: "radio",
                            class: "h-6 w-6 rounded-lg border border-[var(--border-c)]",
                            class: if picked() == hex(c) { "ring-2 ring-[var(--text)] ring-offset-1" },
                            style: "background:{hex(c)}",
                            title: hex(c),
                            "aria-label": hex(c),
                            "aria-checked": (picked() == hex(c)).to_string(),
                            "data-role": "orders-tag-color",
                            onclick: move |_| picked.set(hex(c)),
                        }
                    }
                }
                }
                div { class: "flex justify-end gap-2",
                    button {
                        r#type: "button",
                        class: "h-8 rounded-lg border border-[var(--border-c)] px-3 text-sm hover:bg-[var(--hover-bg)]",
                        "data-role": "orders-tag-cancel",
                        onclick: move |_| on_cancel.call(()),
                        {t("orders.cancel")}
                    }
                    button {
                        r#type: "submit",
                        class: "h-8 rounded-lg bg-[var(--accent-c)] px-3 text-sm font-semibold text-[var(--accent-fg)] disabled:opacity-50",
                        disabled: !ok,
                        "data-role": "orders-tag-save",
                        {if confirm { t("orders.tag_confirm") } else { t("orders.save") }}
                    }
                }
            }
        }
    }
}

fn menu_options(tag: &Tag) -> Vec<Opt> {
    let one = |value: &str, label: &str| Opt {
        value: value.into(),
        label: label.into(),
        ..Opt::default()
    };
    if tag.name == ALL_TAG {
        return vec![one(RESTORE, t("orders.tag_restore"))];
    }
    vec![
        one(RENAME, t("orders.tag_rename")),
        one(
            HIDE,
            if tag.built_in {
                t("orders.tag_hide")
            } else {
                t("orders.tag_delete")
            },
        ),
        one(RESTORE, t("orders.tag_restore")),
    ]
}

/// The row of tags. `on_pick` gets the Filters to run and the tags they spell.
#[component]
pub fn TagRow(
    source: String,
    view: String,
    applied: Query,
    side: Option<SideRun>,
    disabled: bool,
    /// Goes up when orders were saved: the counts are asked again.
    #[props(default)]
    recount: u32,
    on_pick: EventHandler<(Query, Vec<String>)>,
    /// The tags to start with, and counted (tests).
    preset: Option<Tags>,
) -> Element {
    let mut tags = use_signal(|| preset.clone().unwrap_or_default());
    let mut fresh = use_signal(|| preset.is_some());
    let mut req = use_signal(|| 0u32);
    let mut bump = use_signal(|| 0u32);
    let mut note = use_signal(String::new);
    let mut dialog: Signal<Option<Dialog>> = use_signal(|| None);
    let menu: Signal<Option<(String, Option<Point>)>> = use_signal(|| None);
    let menu_open = use_signal(|| false);
    let mut mounts: Signal<BTreeMap<String, Rc<MountedData>>> = use_signal(BTreeMap::new);
    let trigger: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let mut drag: Signal<Option<String>> = use_signal(|| None);
    let mut press = use_signal(|| 0u32);
    // A long press opened the menu: the click that follows the lifted finger is not a choice of the tag.
    let mut swallow = use_signal(|| false);
    // A change of order is on its way to the plugin: another one waits for it.
    let mut pending = use_signal(|| false);
    let mut live = use_signal(String::new);
    let mut add_btn: Signal<Option<Rc<MountedData>>> = use_signal(|| None);
    let has_preset = preset.is_some();
    use_effect(use_reactive!(|source, view, side, recount| {
        let _ = (bump(), recount);
        let k = req.peek().wrapping_add(1);
        req.set(k);
        let Some(side) = side else { return };
        if !has_preset {
            fresh.set(false);
        }
        spawn(async move {
            let answer = side.call("tag", TagOp::Count { view }.stdin(&source)).await;
            if *req.peek() != k {
                return;
            }
            match answer {
                Ok(Side::Tags(t)) => {
                    tags.set(t);
                    fresh.set(true);
                }
                Ok(_) => {}
                Err(e) => note.set(refusal(&e)),
            }
        });
    }));
    // The assistant changed them; saved orders come as `recount`.
    let mut shown_source = use_signal(|| source.clone());
    if *shown_source.peek() != source {
        shown_source.set(source.clone());
    }
    use_hook(|| {
        let mut news = crate::order_window::subscribe();
        spawn(async move {
            loop {
                match news.recv().await {
                    Err(RecvError::Closed) => break,
                    Ok(n) if !n.id.is_empty() || !n.is_of(&shown_source.peek()) => {}
                    _ => *bump.write() += 1,
                }
            }
        });
    });
    // A change at the plugin (create, rename, hide, restore, order): its answer is the new list, the counts
    // are asked again.
    let op = use_callback({
        let (side, source) = (side.clone(), source.clone());
        move |(op, done): (TagOp, Option<Callback<bool>>)| {
            let Some(side) = side.clone() else {
                if let Some(d) = done {
                    d.call(false);
                }
                return;
            };
            let source = source.clone();
            spawn(async move {
                let ok = match side.call("tag", op.stdin(&source)).await {
                    Ok(Side::Tags(mut t)) => {
                        note.set(t.message.clone());
                        if t.counts.is_empty() {
                            t.counts = tags.peek().counts.clone();
                        }
                        tags.set(t);
                        let n = bump.peek().wrapping_add(1);
                        bump.set(n);
                        true
                    }
                    Ok(_) => false,
                    Err(e) => {
                        note.set(refusal(&e));
                        false
                    }
                };
                if let Some(d) = done {
                    d.call(ok);
                }
            });
        }
    });
    // A tag moved: shown in its place at once, then told to the plugin; the focus follows the tag.
    let reorder_to = use_callback(move |(moved, order): (String, Vec<String>)| {
        let cur: Vec<String> = tags.peek().tags.iter().map(|t| t.name.clone()).collect();
        if pending() || order == cur {
            return;
        }
        pending.set(true);
        let place = order.iter().position(|n| *n == moved).map_or(0, |i| i + 1);
        live.set(format!("{} {moved} {place}", t("orders.tag_moved")));
        tags.write().tags.sort_by_key(|t| {
            order
                .iter()
                .position(|n| *n == t.name)
                .unwrap_or(usize::MAX)
        });
        let done = Callback::new(move |_ok: bool| {
            pending.set(false);
            let moved = moved.clone();
            spawn(async move {
                let found = mounts.peek().get(&moved).cloned();
                if let Some(e) = found {
                    let _ = e.set_focus(true).await;
                }
            });
        });
        op.call((TagOp::Order(order), Some(done)));
    });
    let mut dialog_error = use_signal(String::new);
    // Closing gives the focus back to what opened the box: the tag, or the "+".
    let close_dialog = move || {
        let (mut dialog, mut dialog_error) = (dialog, dialog_error);
        let target = match dialog.peek().clone() {
            Some(Dialog::Edit(n) | Dialog::Delete(n)) => mounts.peek().get(&n).cloned(),
            _ => add_btn.peek().clone(),
        };
        dialog.set(None);
        dialog_error.set(String::new());
        spawn(async move {
            if let Some(e) = target {
                let _ = e.set_focus(true).await;
            }
        });
    };
    let shown = tags.read().clone();
    let counted = fresh();
    let sel = shown.selected(&applied);
    let names: Vec<String> = shown.tags.iter().map(|t| t.name.clone()).collect();
    let open_menu = move |name: String, at: Option<Point>| {
        let (mut trigger, mut menu, mut menu_open) = (trigger, menu, menu_open);
        trigger.set(mounts.peek().get(&name).cloned());
        menu.set(Some((name, at)));
        menu_open.set(true);
    };
    if shown.tags.is_empty() && note().is_empty() {
        return rsx! {};
    }
    rsx! {
        div {
            class: "flex shrink-0 flex-wrap items-center gap-2",
            role: "group",
            "aria-label": t("orders.tags"),
            "data-role": "orders-tags",
            for tag in shown.tags.iter() {
                {
                    let name = tag.name.clone();
                    // "Tất cả" is lit only when nothing at all is filtered.
                    let on = if name == ALL_TAG { sel.is_empty() && applied.filters_on() == 0 } else { sel.contains(&name) };
                    let is_all = name == ALL_TAG;
                    rsx! {
                        div { key: "{name}", class: "relative",
                            button {
                                r#type: "button",
                                class: "inline-flex h-7 items-center gap-2 whitespace-nowrap rounded-lg border px-2.5 text-sm font-medium transition-colors hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50",
                                class: if on { "font-semibold ring-2 ring-[var(--text)]" },
                                style: tint(tag.color),
                                title: t("orders.tag_tip"),
                                "aria-pressed": on.to_string(),
                                "data-role": "orders-tag",
                                "data-tag": name.clone(),
                                draggable: (!is_all).to_string(),
                                disabled,
                                onmounted: {
                                    let name = name.clone();
                                    move |e| {
                                        mounts.write().insert(name.clone(), e.data());
                                    }
                                },
                                onclick: {
                                    let (name, sel, applied) = (name.clone(), sel.clone(), applied.clone());
                                    move |_| {
                                        if swallow() {
                                            swallow.set(false);
                                            return;
                                        }
                                        note.set(String::new());
                                        let t = tags.read();
                                        let new = t.toggle(&sel, &name);
                                        on_pick.call((t.apply(&applied, &sel, &new), new));
                                    }
                                },
                                oncontextmenu: {
                                    let name = name.clone();
                                    move |e| {
                                        e.prevent_default();
                                        let p = e.client_coordinates();
                                        open_menu(name.clone(), Some((p.x, p.y)));
                                    }
                                },
                                onkeydown: {
                                    let (name, names) = (name.clone(), names.clone());
                                    move |e: KeyboardEvent| {
                                        let menu_key = e.key() == Key::ContextMenu
                                            || (e.key() == Key::F10 && e.modifiers().contains(Modifiers::SHIFT));
                                        if menu_key {
                                            e.prevent_default();
                                            open_menu(name.clone(), None);
                                            return;
                                        }
                                        // Alt + an arrow moves the tag, for the ones that do not drag.
                                        let at = names.iter().position(|n| *n == name).unwrap_or(0);
                                        let arrow = matches!(e.key(), Key::ArrowLeft | Key::ArrowRight);
                                        if !(e.modifiers().contains(Modifiers::ALT) && arrow) {
                                            return;
                                        }
                                        e.prevent_default();
                                        let onto = match e.key() {
                                            Key::ArrowLeft if at > 0 => names.get(at - 1),
                                            Key::ArrowRight => names.get(at + 1),
                                            _ => None,
                                        };
                                        if let (false, Some(onto)) = (is_all, onto) {
                                            reorder_to.call((name.clone(), reorder(&names, &name, onto)));
                                        }
                                    }
                                },
                                ondragstart: {
                                    let name = name.clone();
                                    move |_| drag.set(Some(name.clone()))
                                },
                                ondragover: move |e| e.prevent_default(),
                                ondrop: {
                                    let (name, names) = (name.clone(), names.clone());
                                    move |e| {
                                        e.prevent_default();
                                        if let Some(moved) = drag.take() {
                                            let order = reorder(&names, &moved, &name);
                                            reorder_to.call((moved, order));
                                        }
                                    }
                                },
                                // A long press on a touch screen is the right click.
                                ontouchstart: {
                                    let name = name.clone();
                                    move |_| {
                                        let k = press.peek().wrapping_add(1);
                                        press.set(k);
                                        let name = name.clone();
                                        spawn(async move {
                                            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                                            if *press.peek() == k {
                                                swallow.set(true);
                                                open_menu(name, None);
                                            }
                                        });
                                    }
                                },
                                ontouchend: move |_| {
                                    let k = press.peek().wrapping_add(1);
                                    press.set(k);
                                },
                                ontouchmove: move |_| {
                                    let k = press.peek().wrapping_add(1);
                                    press.set(k);
                                },
                                span { "{name}" }
                                span {
                                    class: "rounded-lg px-1.5 text-xs font-semibold",
                                    style: "background:color-mix(in srgb,var(--tag) 28%,transparent)",
                                    "data-role": "orders-tag-count",
                                    title: if counted && !shown.counts.get(&name).is_some_and(Option::is_some) { shown.notes.join(" ") },
                                    {count_text(&shown, counted, &name)}
                                }
                            }
                            if let Some((who, at)) = menu().filter(|(w, _)| *w == name) {
                                div {
                                    class: if at.is_some() { "fixed" } else { "absolute left-0 top-full" },
                                    // Kept inside the window: a menu opened near the right edge slides left.
                                    style: at.map(|(x, y)| format!("left:min({x}px,calc(100vw - 16.5rem));top:{y}px")),
                                    PopList {
                                        id: "orders-tag-menu",
                                        label: t("orders.tag_menu"),
                                        options: shown.get(&who).map(menu_options).unwrap_or_default(),
                                        selected: None,
                                        open: menu_open,
                                        trigger,
                                        on_pick: {
                                            let built_in = shown.get(&who).is_none_or(|t| t.built_in);
                                            move |v: String| match v.as_str() {
                                                RENAME => dialog.set(Some(Dialog::Edit(who.clone()))),
                                                // A hidden built-in tag comes back with "Khôi phục"; one the user made does not.
                                                HIDE if built_in => op.call((TagOp::Hide { name: who.clone() }, None)),
                                                HIDE => dialog.set(Some(Dialog::Delete(who.clone()))),
                                                _ => dialog.set(Some(Dialog::Restore)),
                                            }
                                        },
                                    }
                                }
                            }
                        }
                    }
                }
            }
            button {
                r#type: "button",
                class: "inline-flex h-7 w-8 items-center justify-center rounded-lg border border-dashed border-[var(--border-c)] text-[var(--text-muted)] hover:bg-[var(--hover-bg)] disabled:opacity-50",
                title: t("orders.tag_add"),
                "aria-label": t("orders.tag_add"),
                "data-role": "orders-tag-add",
                disabled,
                onmounted: move |e| add_btn.set(Some(e.data())),
                onclick: {
                    let applied = applied.clone();
                    move |_| match tags.read().createable(&applied) {
                        Ok(()) => {
                            note.set(String::new());
                            dialog.set(Some(Dialog::Create(applied.clone())));
                        }
                        Err(CreateErr::Empty) => note.set(t("orders.tag_empty").to_owned()),
                        Err(CreateErr::Many) => note.set(t("orders.tag_many").to_owned()),
                    }
                },
                "+"
            }
            // What the plugin said (a refusal, a tag file it could not read).
            if !note().is_empty() || !shown.notes.is_empty() {
                p {
                    class: "basis-full text-xs text-[var(--text-muted)]",
                    role: "status",
                    "data-role": "orders-tag-note",
                    {if note().is_empty() { shown.notes.join(" ") } else { note() }}
                }
            }
            span { class: "sr-only", role: "status", "aria-live": "polite", "data-role": "orders-tag-live", {live()} }
        }
        if let Some(d) = dialog() {
            TagDialog {
                title: match &d {
                    Dialog::Create(_) => t("orders.tag_new_title"),
                    Dialog::Edit(_) => t("orders.tag_edit_title"),
                    Dialog::Delete(_) => t("orders.tag_delete"),
                    Dialog::Restore => t("orders.tag_restore"),
                }
                .to_owned(),
                message: match &d {
                    Dialog::Delete(n) => format!("{} «{n}»? {}", t("orders.tag_delete_ask"), t("orders.tag_delete_warn")),
                    Dialog::Restore => t("orders.tag_restore_ask").to_owned(),
                    _ => String::new(),
                },
                error: if dialog_error().is_empty() { String::new() } else { dialog_error() },
                initial: match &d {
                    Dialog::Edit(n) => n.clone(),
                    _ => String::new(),
                },
                color: match &d {
                    Dialog::Create(_) => shown.palette.first().copied().map(hex).unwrap_or_default(),
                    Dialog::Edit(n) => shown.get(n).and_then(|t| t.color).map(hex).unwrap_or_default(),
                    _ => String::new(),
                },
                palette: shown.palette.clone(),
                on_cancel: move |()| close_dialog(),
                on_save: move |(name, color): (String, String)| {
                    // The box closes when the plugin took it; a refusal (a name in use) leaves it open with the text.
                    let done = Callback::new(move |ok: bool| {
                        if ok {
                            close_dialog();
                        } else {
                            dialog_error.set(note());
                        }
                    });
                    match dialog() {
                        Some(Dialog::Create(filter)) => op.call((TagOp::Create { name, color, filter }, Some(done))),
                        Some(Dialog::Edit(old)) => op.call((
                            TagOp::Edit {
                                new_name: (name != old).then_some(name),
                                name: old,
                                color: Some(color),
                            },
                            Some(done),
                        )),
                        Some(Dialog::Delete(name)) => op.call((TagOp::Hide { name }, Some(done))),
                        Some(Dialog::Restore) => op.call((TagOp::Restore, Some(done))),
                        None => {}
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::plugin_bang::{Filter, Rel};

    fn tag(name: &str, col: &str, f: Option<Filter>, c: u32, built_in: bool) -> Tag {
        Tag {
            name: name.into(),
            col: col.into(),
            color: Some(Rgb {
                r: (c >> 16) as u8,
                g: (c >> 8) as u8,
                b: c as u8,
            }),
            built_in,
            filter: f,
        }
    }

    pub(crate) fn sample() -> Tags {
        let v = |a: &[&str]| Filter::Values(a.iter().map(|s| (*s).to_owned()).collect());
        let mut t = Tags {
            tags: vec![
                tag(ALL_TAG, "", None, 0x9E9E9E, true),
                tag(
                    "Quá hạn",
                    "HAN",
                    Some(Filter::Rel(Rel::Overdue)),
                    0xE74C3C,
                    true,
                ),
                tag("Đang check", "TT", Some(v(&["Đang check"])), 0xF1C40F, true),
                tag("Của tôi", "TT", Some(v(&["Xong"])), 0x3498DB, false),
            ],
            palette: vec![
                Rgb {
                    r: 0xE7,
                    g: 0x4C,
                    b: 0x3C,
                },
                Rgb {
                    r: 0x34,
                    g: 0x98,
                    b: 0xDB,
                },
            ],
            ..Tags::default()
        };
        for (n, c) in [
            (ALL_TAG, Some(48)),
            ("Quá hạn", Some(12)),
            ("Đang check", None),
        ] {
            t.counts.insert(n.into(), c);
        }
        t
    }

    #[derive(Props, Clone, PartialEq)]
    struct P {
        applied: Query,
        fresh: Option<Tags>,
        busy: bool,
    }

    #[allow(non_snake_case)]
    fn Root(p: P) -> Element {
        rsx! {
            TagRow {
                source: "Đơn hàng".to_owned(),
                view: "ALL".to_owned(),
                applied: p.applied,
                disabled: p.busy,
                on_pick: |_| {},
                preset: p.fresh,
            }
        }
    }

    fn html(applied: Query, tags: Option<Tags>, busy: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            Root,
            P {
                applied,
                fresh: tags,
                busy,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// BG-138: the row: each tag has its name and count; "Tất cả" is picked when nothing else is; corners
    /// are 8 px (no pill); a "+" at the end; the hint of the right click.
    #[test]
    fn bg_138_the_row() {
        let s = html(Query::default(), Some(sample()), false);
        assert_eq!(s.matches("data-role=\"orders-tag\"").count(), 4);
        for want in [
            "role=\"group\"",
            "Quá hạn",
            "Đang check",
            "data-role=\"orders-tag-add\"",
            "title=\"Chuột phải: sửa tag\"",
            "rounded-lg",
            "border-dashed",
        ] {
            assert!(s.contains(want), "missing {want}");
        }
        assert!(!s.contains("rounded-full"));
        let count = |s: &str, name: &str| {
            let at = s.find(&format!("data-tag=\"{name}\"")).unwrap();
            let rest = &s[at..];
            let from = rest.find("data-role=\"orders-tag-count\"").unwrap();
            let rest = &rest[from..];
            rest[rest.find('>').unwrap() + 1..rest.find('<').unwrap()].to_owned()
        };
        assert_eq!(count(&s, ALL_TAG), "48");
        assert_eq!(count(&s, "Quá hạn"), "12");
        assert_eq!(
            count(&s, "Đang check"),
            "–",
            "the plugin could not count it"
        );
        let pressed = |s: &str, name: &str| {
            let at = s.find(&format!("data-tag=\"{name}\"")).unwrap();
            let from = s[..at].rfind("<button").unwrap();
            s[from..at].contains("aria-pressed=\"true\"")
        };
        assert!(pressed(&s, ALL_TAG) && !pressed(&s, "Quá hạn"));
        assert_eq!(s.matches("draggable=\"true\"").count(), 3);
        assert_eq!(s.matches("draggable=\"false\"").count(), 1, "Tất cả stays");
    }

    /// BG-139: the Filters decide which tags are picked; the picked one has a thick ring and
    /// `aria-pressed`; "Tất cả" is off then.
    #[test]
    fn bg_139_picked_follow_filters() {
        let q = Query::default().toggle_rel("HAN", Rel::Overdue);
        let s = html(q, Some(sample()), false);
        assert_eq!(s.matches("aria-pressed=\"true\"").count(), 1);
        assert!(s.contains("ring-2"));
        let at = s.find("data-tag=\"Quá hạn\"").unwrap();
        assert!(
            s[..at]
                .rfind("<button")
                .map(|f| s[f..at].contains("aria-pressed=\"true\""))
                .unwrap()
        );
    }

    /// BG-140: while the plugin counts the counts read "…"; with no tags and no plugin there is no row.
    #[test]
    fn bg_140_counting_and_empty() {
        let t = sample();
        assert_eq!(count_text(&t, false, "Quá hạn"), "…");
        assert_eq!(count_text(&t, true, "Quá hạn"), "12");
        assert_eq!(count_text(&t, true, "Đang check"), "–");
        assert_eq!(count_text(&t, true, "Lạ"), "–");
        let s = html(Query::default(), None, false);
        assert!(!s.contains("orders-tags"));
    }

    /// BG-141: while the plugin works the tags are off.
    #[test]
    fn bg_141_busy() {
        let s = html(Query::default(), Some(sample()), true);
        assert!(s.matches("disabled").count() >= 5);
    }

    /// BG-142: the right-click menu: three items, a built-in tag is hidden and a made one deleted,
    /// "Tất cả" only restores.
    #[test]
    fn bg_142_menu_items() {
        let t = sample();
        let items = |n: &str| {
            menu_options(t.get(n).unwrap())
                .into_iter()
                .map(|o| o.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            items("Quá hạn"),
            ["Đổi tên và màu", "Ẩn tag", "Khôi phục tag mặc định"]
        );
        assert_eq!(
            items("Của tôi"),
            ["Đổi tên và màu", "Xóa tag", "Khôi phục tag mặc định"]
        );
        assert_eq!(items(ALL_TAG), ["Khôi phục tag mặc định"]);
    }

    /// BG-143: the dialog: a name (40 at most), the palette as a radio group with one colour on, Hủy and Lưu;
    /// Lưu is off while the name is empty.
    #[test]
    fn bg_143_dialog() {
        #[derive(Props, Clone, PartialEq)]
        struct D {
            initial: String,
        }
        #[allow(non_snake_case)]
        fn Dlg(p: D) -> Element {
            rsx! {
                TagDialog {
                    title: "Tạo tag".to_owned(),
                    initial: p.initial,
                    color: "#3498DB".to_owned(),
                    palette: sample().palette,
                    on_save: |_| {},
                    on_cancel: |()| {},
                }
            }
        }
        let render = |initial: &str| {
            let mut dom = VirtualDom::new_with_props(
                Dlg,
                D {
                    initial: initial.into(),
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let s = render("");
        for want in [
            "role=\"dialog\"",
            "aria-modal=\"true\"",
            "maxlength=\"40\"",
            "role=\"radiogroup\"",
            "Hủy",
            "Lưu",
        ] {
            assert!(s.contains(want), "missing {want}");
        }
        assert_eq!(s.matches("role=\"radio\"").count(), 2);
        assert_eq!(s.matches("aria-checked=\"true\"").count(), 1);
        let save = s.find("data-role=\"orders-tag-save\"").unwrap();
        assert!(s[s[..save].rfind("<button").unwrap()..save].contains("disabled="));
        let s = render("Việc A");
        let save = s.find("data-role=\"orders-tag-save\"").unwrap();
        assert!(!s[s[..save].rfind("<button").unwrap()..save].contains("disabled="));
    }

    /// BG-148: a box that only confirms: the message and no name or colours; the button says so.
    #[test]
    fn bg_148_confirm_dialog() {
        #[allow(non_snake_case)]
        fn Dlg() -> Element {
            rsx! {
                TagDialog {
                    title: "Xóa tag".to_owned(),
                    initial: String::new(),
                    color: String::new(),
                    palette: sample().palette,
                    message: "Xóa tag «A»? Không khôi phục lại được.".to_owned(),
                    error: "Tên đã có".to_owned(),
                    on_save: |_| {},
                    on_cancel: |()| {},
                }
            }
        }
        let mut dom = VirtualDom::new(Dlg);
        dom.rebuild_in_place();
        let s = dioxus_ssr::render(&dom);
        assert!(
            s.contains("data-role=\"orders-tag-confirm\"")
                && s.contains("Không khôi phục lại được.")
        );
        assert!(!s.contains("orders-tag-name") && !s.contains("radiogroup"));
        assert!(s.contains("Đồng ý") && s.contains("data-role=\"orders-tag-error\""));
        let save = s.find("data-role=\"orders-tag-save\"").unwrap();
        assert!(
            !s[s[..save].rfind("<button").unwrap()..save].contains("disabled="),
            "confirm is not off"
        );
    }

    /// BG-149: "Tất cả" is lit only when nothing is filtered; a filter no tag spells keeps it off; the notes
    /// of the plugin show under the row.
    #[test]
    fn bg_149_all_lit_and_notes() {
        let lit = |s: &str| {
            let at = s.find("data-tag=\"Tất cả\"").unwrap();
            s[s[..at].rfind("<button").unwrap()..at].contains("aria-pressed=\"true\"")
        };
        assert!(lit(&html(Query::default(), Some(sample()), false)));
        let other = Query::default().toggle_value("TT", "Zzz");
        assert!(!lit(&html(other, Some(sample()), false)));
        let mut t = sample();
        t.notes = vec!["tag.json hỏng".into()];
        let s = html(Query::default(), Some(t), false);
        assert!(s.contains("data-role=\"orders-tag-note\"") && s.contains("tag.json hỏng"));
        assert!(s.contains("data-role=\"orders-tag-live\"") && s.contains("aria-live=\"polite\""));
    }
}
