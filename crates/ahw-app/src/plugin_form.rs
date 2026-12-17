//! G13 A2: the read-only look of a plugin tab's `form` (spec items 3 to 8, step 2 item 3).
//! Editing is A3; this component only draws.

use ahw_core::format::DateFormat;
use ahw_core::plugin_tab::{Field, FieldKind, FieldValue, Form, FormChoice, FormIcon, Rgb};
use dioxus::prelude::*;

use crate::display::use_display;
use crate::files_menu::{FileShell, SystemShell};
use crate::strings::t;

/// `--surface` of the two themes (see `assets/app.css`; a test keeps them equal).
const DARK_SURFACE: Rgb = Rgb {
    r: 0x1b,
    g: 0x1b,
    b: 0x1c,
};
const LIGHT_SURFACE: Rgb = Rgb {
    r: 0xff,
    g: 0xff,
    b: 0xff,
};
/// A pill closer than this to the surface it sits on gets an outline (spec item 7).
const OUTLINE_BELOW: f64 = 1.5;
const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };
const WHITE: Rgb = LIGHT_SURFACE;

/// Which theme surfaces a pill is too close to, so that it needs an outline there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Border {
    pub dark: bool,
    pub light: bool,
}

/// WCAG relative luminance.
fn luminance(c: Rgb) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG contrast ratio, 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// The text colour that reads best on `bg` (white or black, whichever contrasts more, so at
/// least 4.58), and the themes on which `bg` is so near the surface that it needs an outline.
pub fn pill_colors(bg: Rgb) -> (Rgb, Border) {
    let fg = if contrast(WHITE, bg) >= contrast(BLACK, bg) {
        WHITE
    } else {
        BLACK
    };
    let border = Border {
        dark: contrast(bg, DARK_SURFACE) < OUTLINE_BELOW,
        light: contrast(bg, LIGHT_SURFACE) < OUTLINE_BELOW,
    };
    (fg, border)
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Only an `https://` address with something after it is opened (spec item 6).
fn is_https(url: &str) -> bool {
    url.strip_prefix("https://")
        .is_some_and(|rest| !rest.trim().is_empty())
}

fn open_link(url: &str) {
    if !is_https(url) {
        return;
    }
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(program).arg(url).spawn() {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("{program} {url}: {e}");
    }
}

const OUTLINE: &str = "border border-transparent";
const PILL: &str = "inline-flex min-w-0 max-w-full items-center gap-1.5 rounded-full text-xs";

/// Classes and style of something coloured like a pill: the colour, or the neutral look.
fn tone(color: Option<Rgb>) -> (String, Option<String>) {
    match color {
        Some(bg) => {
            let (fg, b) = pill_colors(bg);
            // A class per theme would put `.theme-dark` first in app.css, where its tests look for the variables.
            let class = if b.dark || b.light {
                "border border-[var(--text-muted)]".to_owned()
            } else {
                OUTLINE.to_owned()
            };
            (
                class,
                Some(format!("background-color:{};color:{}", hex(bg), hex(fg))),
            )
        }
        None => (
            "border border-[var(--border-c)] bg-[var(--hover-bg)] text-[var(--text)]".into(),
            None,
        ),
    }
}

fn pill(label: &str, color: Option<Rgb>) -> Element {
    let (class, style) = tone(color);
    rsx! {
        span {
            class: format!("{PILL} {class} px-2.5 py-0.5"),
            style,
            title: label.to_owned(),
            "data-role": "form-pill",
            "data-neutral": color.is_none().then_some("true"),
            span { class: "truncate", {label.to_owned()} }
        }
    }
}

/// Up to two capitals: the first letters of the first and the last word.
fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|w| w.chars().next());
    let last = words.last().and_then(|w| w.chars().next());
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

fn person(name: &str, color: Option<Rgb>) -> Element {
    let (class, style) = tone(color);
    rsx! {
        span {
            class: format!("{PILL} {class} py-0.5 pl-0.5 pr-2.5"),
            style,
            title: name.to_owned(),
            "data-role": "form-person",
            span {
                class: "flex h-5 w-5 shrink-0 items-center justify-center rounded-full border border-current text-[10px] font-semibold",
                "aria-hidden": "true",
                {initials(name)}
            }
            span { class: "truncate", {name.to_owned()} }
        }
    }
}

/// The choice a stored value names, or none for a value the plugin did not list.
fn named<'a>(choices: &'a [FormChoice], value: &str) -> Option<&'a FormChoice> {
    choices.iter().find(|c| c.value == value)
}

fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{n:.0}")
    } else {
        n.to_string()
    }
}

fn date(d: chrono::NaiveDate, f: DateFormat) -> String {
    match f {
        DateFormat::Dmy => d.format("%d/%m/%Y").to_string(),
        DateFormat::Ymd => d.format("%Y/%m/%d").to_string(),
    }
}

fn icon(i: FormIcon) -> Element {
    let paths: &[&str] = match i {
        FormIcon::Text => &["M5 6h14M12 6v12M9 18h6"],
        FormIcon::Multiline => &["M4 6h16M4 10h16M4 14h16M4 18h9"],
        FormIcon::Number => &["M5 9h14M5 15h14M10 4L8 20M16 4l-2 16"],
        FormIcon::Calendar => &["M4 6h16v14H4zM4 10h16M8 3v4M16 3v4"],
        FormIcon::Clock => &["M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18", "M12 7v5l3 2"],
        FormIcon::Choice => &[
            "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18",
            "M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6",
        ],
        FormIcon::Tags => &["M3 12l9-9h8v8l-9 9z", "M16 8h.01"],
        FormIcon::Person => &[
            "M12 4a4 4 0 1 0 0 8a4 4 0 1 0 0-8",
            "M4 21c0-4 4-6 8-6s8 2 8 6",
        ],
        FormIcon::Link => &[
            "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1",
            "M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
        ],
        FormIcon::Files => {
            &["M21 12l-8.5 8.5a5 5 0 0 1-7-7L14 5a3.5 3.5 0 0 1 5 5l-8.5 8.5a2 2 0 0 1-3-3L15 8"]
        }
    };
    rsx! {
        svg {
            class: "h-3.5 w-3.5 shrink-0",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.8",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            for d in paths.iter() {
                path { d: *d }
            }
        }
    }
}

fn is_empty(v: &FieldValue) -> bool {
    match v {
        FieldValue::Empty => true,
        FieldValue::Many(v) => v.is_empty(),
        FieldValue::Files(v) => v.is_empty(),
        _ => false,
    }
}

/// What a field shows below its label.
fn value_of(f: &Field, fmt: DateFormat) -> Element {
    if is_empty(&f.value) {
        return rsx! {
            span { class: "text-sm text-[var(--text-muted)]", "data-role": "form-placeholder",
                {f.placeholder.clone()}
            }
        };
    }
    const TEXT: &str = "break-words text-sm";
    match (&f.kind, &f.value) {
        (FieldKind::Multiline, FieldValue::Text(s)) => rsx! {
            p { class: format!("whitespace-pre-wrap {TEXT}"), {s.clone()} }
        },
        (FieldKind::Link, FieldValue::Text(s)) if is_https(s) => {
            let url = s.clone();
            rsx! {
                button {
                    class: format!("{TEXT} break-all text-left text-[var(--accent-c)] underline"),
                    r#type: "button",
                    title: s.clone(),
                    "data-role": "form-link",
                    onclick: move |_| open_link(&url),
                    {s.clone()}
                }
            }
        }
        (FieldKind::Choice, FieldValue::Text(v)) => {
            let c = named(&f.choices, v);
            let label = c.map_or(v.as_str(), |c| c.label.as_str());
            // Own row, so that the pill is as wide as its text and not the whole cell.
            rsx! { div { class: "flex min-w-0", {pill(label, c.and_then(|c| c.color))} } }
        }
        (FieldKind::MultiChoice | FieldKind::Person, FieldValue::Many(vs)) => rsx! {
            div { class: "flex min-w-0 flex-wrap gap-1.5",
                for (i, v) in vs.iter().enumerate() {
                    {
                        let c = named(&f.choices, v);
                        let (label, color) = (c.map_or(v.as_str(), |c| c.label.as_str()), c.and_then(|c| c.color));
                        rsx! {
                            span { key: "{i}", class: "flex min-w-0 max-w-full",
                                if f.kind == FieldKind::Person { {person(label, color)} } else { {pill(label, color)} }
                            }
                        }
                    }
                }
            }
        },
        (_, FieldValue::Files(files)) => rsx! {
            ul { class: "flex min-w-0 flex-col gap-1",
                for (i, file) in files.iter().enumerate() {
                    li { key: "{i}", class: "truncate text-sm", title: file.name.clone(), "data-role": "form-file",
                        {file.name.clone()}
                    }
                }
            }
        },
        (_, FieldValue::Text(s)) => rsx! { p { class: TEXT, {s.clone()} } },
        (_, FieldValue::Number(n)) => rsx! { p { class: TEXT, {number(*n)} } },
        (_, FieldValue::Date(d)) => rsx! { p { class: TEXT, {date(*d, fmt)} } },
        (_, FieldValue::DateTime(dt)) => rsx! {
            p { class: TEXT, {format!("{} {}", date(dt.date(), fmt), dt.format("%H:%M"))} }
        },
        (_, FieldValue::Many(vs)) => rsx! { p { class: TEXT, {vs.join(", ")} } },
        (_, FieldValue::Empty) => rsx! {},
    }
}

fn kind_name(k: FieldKind) -> &'static str {
    match k {
        FieldKind::Text => "text",
        FieldKind::Multiline => "multiline",
        FieldKind::Number => "number",
        FieldKind::Date => "date",
        FieldKind::DateTime => "datetime",
        FieldKind::Choice => "choice",
        FieldKind::MultiChoice => "multichoice",
        FieldKind::Person => "person",
        FieldKind::Link => "link",
        FieldKind::Files => "files",
    }
}

/// The record of a `form`, field by field. Read-only until G13 A3.
#[component]
pub fn FormView(form: Form) -> Element {
    let fmt = use_display().date;
    let mut copied = use_signal(|| false);
    let header = form.header.clone();
    let name = (header.as_ref())
        .map(|h| h.title.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| t("form.label").to_owned());
    rsx! {
        div {
            class: "flex min-w-0 flex-col overflow-hidden rounded-lg border border-[var(--border-c)] bg-[var(--surface)] [container-type:inline-size]",
            role: "group",
            "aria-label": name,
            "data-role": "plugin-form",
            if let Some(h) = header {
                {
                    let (class, style) = match h.color {
                        Some(c) => ("", Some(format!("background-color:{};color:{}", hex(c), hex(pill_colors(c).0)))),
                        None => ("bg-[var(--accent-c)] text-[var(--accent-fg)]", None),
                    };
                    rsx! {
                        div {
                            class: format!("flex flex-wrap items-start justify-between gap-3 px-4 py-3 {class}"),
                            style,
                            "data-role": "form-header",
                            div { class: "flex min-w-0 flex-col gap-0.5",
                                if !h.subtitle.is_empty() {
                                    p { class: "break-words text-xs opacity-90", {h.subtitle.clone()} }
                                }
                                h3 { class: "break-words text-xl font-semibold", {h.title.clone()} }
                            }
                            if let Some(link) = h.link {
                                div { class: "flex flex-col items-end gap-1",
                                    button {
                                        class: "rounded border border-current px-2 py-1 text-xs font-medium",
                                        r#type: "button",
                                        "aria-label": t("form.copy_link"),
                                        "data-role": "form-copy-link",
                                        onclick: move |_| {
                                            SystemShell.copy(&link);
                                            copied.set(true);
                                        },
                                        {t("form.copy_link")}
                                    }
                                    if copied() {
                                        span { class: "text-xs", role: "status", {t("form.copied")} }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for (g, group) in form.groups.iter().enumerate() {
                section { key: "{g}", class: "flex min-w-0 flex-col gap-3 border-t border-[var(--border-c)] p-4 first:border-t-0", "data-role": "form-group",
                    if !group.title.is_empty() {
                        h4 { class: "break-words text-sm font-semibold", {group.title.clone()} }
                    }
                    div { class: "grid grid-cols-1 gap-x-6 gap-y-4 [@container(min-width:600px)]:grid-cols-2 [@container(min-width:900px)]:grid-cols-3",
                        for (i, f) in group.fields.iter().enumerate() {
                            div {
                                key: "{i}",
                                class: if matches!(f.kind, FieldKind::Multiline | FieldKind::Files) { "col-span-full flex min-w-0 flex-col gap-1" } else { "flex min-w-0 flex-col gap-1" },
                                "data-field": f.name.clone(),
                                "data-kind": kind_name(f.kind),
                                div { class: "flex min-w-0 items-center gap-1.5 text-xs text-[var(--text-muted)]",
                                    {icon(f.icon)}
                                    span { class: "truncate", title: f.label.clone(), "data-role": "form-label",
                                        {if f.required { format!("{} *", f.label) } else { f.label.clone() }}
                                    }
                                }
                                {value_of(f, fmt)}
                            }
                        }
                    }
                }
            }
            if form.truncated {
                p { class: "border-t border-[var(--border-c)] p-4 text-xs text-[var(--text-muted)]", role: "note", "data-role": "form-truncated",
                    {t("form.truncated")}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::format::{DateFormat, Display};
    use ahw_core::plugin_tab::{
        Field, FieldKind, FieldValue, FileRef, FormChoice, FormGroup, FormHeader,
    };
    use chrono::{NaiveDate, NaiveDateTime};

    use crate::display::DisplayCtx;

    const CSS: &str = include_str!("../assets/app.css");
    const SRC: &str = include_str!("plugin_form.rs");

    fn rgb(hex: &str) -> Rgb {
        let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).expect("hex");
        Rgb {
            r: (n >> 16) as u8,
            g: (n >> 8) as u8,
            b: n as u8,
        }
    }

    #[derive(Clone, PartialEq, Props)]
    struct RootProps {
        form: Form,
        date: DateFormat,
    }

    #[allow(non_snake_case)]
    fn Root(p: RootProps) -> Element {
        use_context_provider(|| {
            DisplayCtx(Signal::new(Display {
                offset_min: 0,
                date: p.date,
            }))
        });
        rsx! { FormView { form: p.form } }
    }

    fn render(form: Form, date: DateFormat) -> String {
        let mut dom = VirtualDom::new_with_props(Root, RootProps { form, date });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn html(form: Form) -> String {
        render(form, DateFormat::Dmy)
    }

    fn field(name: &str, kind: FieldKind, value: FieldValue) -> Field {
        Field {
            name: name.into(),
            label: format!("Nhãn {name}"),
            kind,
            value,
            choices: vec![],
            editable: false,
            required: false,
            placeholder: "Nhập giá trị".into(),
            icon: kind.icon(),
            open: None,
        }
    }

    fn form_of(fields: Vec<Field>) -> Form {
        Form {
            header: None,
            groups: vec![FormGroup {
                title: "Mục một".into(),
                fields,
            }],
            save: None,
            truncated: false,
        }
    }

    fn choice(value: &str, color: Option<&str>) -> FormChoice {
        FormChoice {
            value: value.into(),
            label: format!("Chọn {value}"),
            color: color.map(rgb),
        }
    }

    /// The HTML of the cell of field `name`, from its opening tag to the next cell.
    fn cell<'a>(html: &'a str, name: &str) -> &'a str {
        let at = html
            .find(&format!("data-field=\"{name}\""))
            .unwrap_or_else(|| panic!("no cell {name} in {html}"));
        let start = html[..at].rfind("<div").expect("cell tag");
        let end = html[at + 1..]
            .find("data-field=\"")
            .map_or(html.len(), |i| {
                html[..at + 1 + i].rfind("<div").expect("next cell")
            });
        &html[start..end]
    }

    fn count(html: &str, what: &str) -> usize {
        html.matches(what).count()
    }

    #[test]
    fn bm_20_the_header_has_subtitle_title_and_colour_or_the_accent() {
        let mut f = form_of(vec![]);
        f.header = Some(FormHeader {
            title: "ĐH-001".into(),
            subtitle: "Đơn hàng".into(),
            color: Some(rgb("#112233")),
            link: None,
        });
        let h = html(f.clone());
        assert!(h.contains("data-role=\"form-header\""), "{h}");
        assert!(h.contains("background-color:#112233"), "{h}");
        let (sub, title) = (
            h.find(">Đơn hàng<").expect("sub"),
            h.find(">ĐH-001<").expect("t"),
        );
        assert!(sub < title, "subtitle above title: {h}");
        f.header.as_mut().expect("h").color = None;
        let h = html(f.clone());
        assert!(h.contains("bg-[var(--accent-c)]"), "{h}");
        assert!(!h.contains("background-color"), "{h}");
        f.header = None;
        assert!(!html(f).contains("form-header"));
    }

    #[test]
    fn bm_21_the_grid_has_one_two_and_three_columns_by_container_and_no_fixed_width() {
        let h = html(form_of(vec![field(
            "a",
            FieldKind::Text,
            FieldValue::Text("x".into()),
        )]));
        for c in [
            "grid-cols-1",
            "[@container(min-width:600px)]:grid-cols-2",
            "[@container(min-width:900px)]:grid-cols-3",
            "[container-type:inline-size]",
        ] {
            assert!(h.contains(c), "{c} in {h}");
        }
        assert!(!h.contains("w-["), "no fixed width: {h}");
        assert!(!h.contains("overflow-x"), "no sideways scroll: {h}");
        assert!(
            CSS.contains("@container(min-width:900px)"),
            "the css has the rules"
        );
        assert!(CSS.contains("container-type:inline-size"));
        // At 900 px the 3 columns come last, so they win over the 2 columns.
        let (two, three) = (
            CSS.find("@container(min-width:600px)").expect("600"),
            CSS.find("@container(min-width:900px)").expect("900"),
        );
        assert!(two < three);
    }

    #[test]
    fn bm_22_multiline_and_files_take_the_whole_row() {
        let h = html(form_of(vec![
            field("t", FieldKind::Text, FieldValue::Text("x".into())),
            field("m", FieldKind::Multiline, FieldValue::Text("x".into())),
            field("f", FieldKind::Files, FieldValue::Empty),
            field("n", FieldKind::Number, FieldValue::Number(1.0)),
        ]));
        assert!(cell(&h, "m").contains("col-span-full"));
        assert!(cell(&h, "f").contains("col-span-full"));
        assert!(!cell(&h, "t").contains("col-span-full"));
        assert!(!cell(&h, "n").contains("col-span-full"));
        assert!(CSS.contains(".col-span-full"));
    }

    #[test]
    fn bm_23_a_choice_is_a_pill_in_its_colour_and_an_unknown_one_is_neutral() {
        let mut one = field("c", FieldKind::Choice, FieldValue::Text("a".into()));
        one.choices = vec![choice("a", Some("#ff0000")), choice("b", None)];
        let mut many = field(
            "m",
            FieldKind::MultiChoice,
            FieldValue::Many(vec!["a".into(), "zzz".into()]),
        );
        many.choices = one.choices.clone();
        let h = html(form_of(vec![one, many]));
        let c = cell(&h, "c");
        assert!(c.contains("background-color:#ff0000"), "{c}");
        assert!(c.contains("Chọn a"), "{c}");
        assert_eq!(count(c, "data-role=\"form-pill\""), 1);
        let m = cell(&h, "m");
        assert_eq!(count(m, "data-role=\"form-pill\""), 2, "{m}");
        assert_eq!(count(m, "background-color:#ff0000"), 1, "{m}");
        assert_eq!(count(m, "data-neutral=\"true\""), 1, "{m}");
        assert!(m.contains("zzz"), "{m}");
    }

    /// `--surface` of the theme block that starts at `selector`.
    fn surface(selector: &str) -> Rgb {
        let from = CSS.find(selector).expect(selector);
        let block = &CSS[from..from + CSS[from..].find('}').expect("end")];
        let v = block.find("--surface:").expect("--surface");
        let hex = block[v + "--surface:".len()..].trim_start();
        rgb(&hex[..7])
    }

    #[test]
    fn bm_24_pill_text_is_readable_and_a_pill_near_the_surface_gets_an_outline() {
        let (dark, light) = (surface(".theme-dark {"), surface(".theme-light {"));
        let ink = |c: Rgb| (c.r as u32 + c.g as u32 + c.b as u32) / 3;
        assert!(
            ink(pill_colors(rgb("#101010")).0) > 200,
            "dark bg, light text"
        );
        assert!(
            ink(pill_colors(rgb("#fafafa")).0) < 60,
            "light bg, dark text"
        );
        let mut worst = f64::MAX;
        for r in (0..=255u8).step_by(17) {
            for g in (0..=255u8).step_by(17) {
                for b in (0..=255u8).step_by(17) {
                    let bg = Rgb { r, g, b };
                    worst = worst.min(contrast(pill_colors(bg).0, bg));
                }
            }
        }
        assert!(worst >= 4.5, "worst contrast {worst}");
        // Both themes: the pill whose colour is the theme's own surface needs the outline there.
        let (fg, b) = pill_colors(dark);
        assert!(b.dark && !b.light, "{b:?}");
        assert!(contrast(fg, dark) >= 4.5);
        let (_, b) = pill_colors(light);
        assert!(b.light && !b.dark, "{b:?}");
        let (_, b) = pill_colors(rgb("#e03131"));
        assert!(!b.dark && !b.light, "a strong colour needs none: {b:?}");
        // The outline shows in the page; a strong colour has none.
        let mut f = field("c", FieldKind::Choice, FieldValue::Text("a".into()));
        f.choices = vec![choice("a", Some("#ffffff"))];
        let h = html(form_of(vec![f.clone()]));
        assert!(h.contains("border-[var(--text-muted)]"), "{h}");
        f.choices = vec![choice("a", Some("#e03131"))];
        let h = html(form_of(vec![f]));
        assert!(!h.contains("border-[var(--text-muted)]"), "{h}");
    }

    #[test]
    fn bm_25_a_person_shows_initials_and_name() {
        let mut f = field(
            "p",
            FieldKind::Person,
            FieldValue::Many(vec!["u1".into(), "bob".into()]),
        );
        f.choices = vec![FormChoice {
            value: "u1".into(),
            label: "Nguyễn Văn An".into(),
            color: Some(rgb("#2f9e44")),
        }];
        let h = html(form_of(vec![f]));
        let p = cell(&h, "p");
        assert_eq!(count(p, "data-role=\"form-person\""), 2, "{p}");
        assert!(p.contains("Nguyễn Văn An"), "{p}");
        assert!(p.contains(">NA<"), "{p}");
        assert!(p.contains("background-color:#2f9e44"), "{p}");
        assert!(p.contains("bob") && p.contains(">B<"), "{p}");
    }

    #[test]
    fn bm_26_dates_follow_the_app_format_and_multiline_keeps_its_breaks() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).expect("date");
        let t: NaiveDateTime = d.and_hms_opt(9, 30, 0).expect("time");
        let f = form_of(vec![
            field("d", FieldKind::Date, FieldValue::Date(d)),
            field("t", FieldKind::DateTime, FieldValue::DateTime(t)),
            field(
                "m",
                FieldKind::Multiline,
                FieldValue::Text("một\nhai".into()),
            ),
            field("i", FieldKind::Number, FieldValue::Number(3.0)),
            field("x", FieldKind::Number, FieldValue::Number(2.5)),
        ]);
        let h = render(f.clone(), DateFormat::Dmy);
        assert!(cell(&h, "d").contains("17/12/2026"), "{h}");
        assert!(cell(&h, "t").contains("17/12/2026 09:30"), "{h}");
        let h = render(f, DateFormat::Ymd);
        assert!(cell(&h, "d").contains("2026/12/17"), "{h}");
        assert!(cell(&h, "t").contains("2026/12/17 09:30"), "{h}");
        assert!(cell(&h, "m").contains("whitespace-pre-wrap"), "{h}");
        assert!(cell(&h, "m").contains("một\nhai"), "{h}");
        assert!(cell(&h, "i").contains(">3<"), "{h}");
        assert!(cell(&h, "x").contains(">2.5<"), "{h}");
    }

    #[test]
    fn bm_27_a_link_is_clickable_only_for_https_and_files_are_listed() {
        let h = html(form_of(vec![
            field(
                "a",
                FieldKind::Link,
                FieldValue::Text("https://example.com/x".into()),
            ),
            field(
                "b",
                FieldKind::Link,
                FieldValue::Text("http://example.com".into()),
            ),
            field(
                "c",
                FieldKind::Link,
                FieldValue::Text("javascript:alert(1)".into()),
            ),
            field(
                "f",
                FieldKind::Files,
                FieldValue::Files(vec![
                    FileRef {
                        name: "bản vẽ.pdf".into(),
                        value: "1".into(),
                    },
                    FileRef {
                        name: "ảnh.png".into(),
                        value: "2".into(),
                    },
                ]),
            ),
        ]));
        let a = cell(&h, "a");
        assert!(
            a.contains("<button") && a.contains("data-role=\"form-link\""),
            "{a}"
        );
        assert!(a.contains("https://example.com/x"));
        assert!(!cell(&h, "b").contains("<button"), "{h}");
        assert!(cell(&h, "b").contains("http://example.com"));
        assert!(!cell(&h, "c").contains("<button"), "{h}");
        let f = cell(&h, "f");
        assert_eq!(count(f, "data-role=\"form-file\""), 2, "{f}");
        assert!(f.contains("bản vẽ.pdf") && f.contains("ảnh.png"));
        assert!(is_https("https://a.b") && !is_https("http://a.b") && !is_https("https://"));
    }

    #[test]
    fn bm_28_an_empty_field_shows_its_placeholder_dimmed() {
        let mut p = field("p", FieldKind::Text, FieldValue::Empty);
        p.placeholder = "Nhập tên đơn".into();
        let h = html(form_of(vec![
            p,
            field("m", FieldKind::MultiChoice, FieldValue::Many(vec![])),
            field("f", FieldKind::Files, FieldValue::Files(vec![])),
        ]));
        for name in ["p", "m", "f"] {
            let c = cell(&h, name);
            assert!(c.contains("data-role=\"form-placeholder\""), "{c}");
            assert!(c.contains("text-[var(--text-muted)]"), "{c}");
        }
        assert!(cell(&h, "p").contains("Nhập tên đơn"));
        assert!(cell(&h, "m").contains("Nhập giá trị"));
    }

    #[test]
    fn bm_29_a_long_pill_or_name_is_cut_and_keeps_its_full_text_in_title() {
        let long = "Một nhãn rất dài ".repeat(8);
        let mut c = field("c", FieldKind::Choice, FieldValue::Text("a".into()));
        c.choices = vec![FormChoice {
            value: "a".into(),
            label: long.clone(),
            color: None,
        }];
        let mut p = field("p", FieldKind::Person, FieldValue::Many(vec!["a".into()]));
        p.choices = c.choices.clone();
        let h = html(form_of(vec![c, p]));
        for name in ["c", "p"] {
            let c = cell(&h, name);
            assert!(c.contains("truncate"), "{c}");
            assert!(c.contains(&format!("title=\"{long}\"")), "{c}");
        }
    }

    #[test]
    fn bm_30_the_copy_link_button_exists_only_with_a_link() {
        let mut f = form_of(vec![]);
        f.header = Some(FormHeader {
            title: "T".into(),
            subtitle: String::new(),
            color: None,
            link: Some("https://example.com/item/1".into()),
        });
        let h = html(f.clone());
        assert!(h.contains("aria-label=\"Sao chép liên kết\""), "{h}");
        crate::a11y::assert_controls_named(&h);
        f.header.as_mut().expect("h").link = None;
        let h = html(f);
        assert!(!h.contains("Sao chép liên kết"), "{h}");
        assert!(!h.contains("<button"), "{h}");
    }

    #[test]
    fn bm_31_everything_is_named_the_required_star_shows_and_the_colours_exist_in_both_themes() {
        let mut f = form_of(vec![
            field(
                "a",
                FieldKind::Link,
                FieldValue::Text("https://example.com".into()),
            ),
            field("b", FieldKind::Text, FieldValue::Empty),
        ]);
        f.groups[0].fields[1].required = true;
        f.header = Some(FormHeader {
            title: "T".into(),
            subtitle: "S".into(),
            color: None,
            link: Some("https://example.com".into()),
        });
        let h = html(f);
        crate::a11y::assert_controls_named(&h);
        assert!(cell(&h, "b").contains("Nhãn b *"), "{h}");
        assert!(!cell(&h, "a").contains(" *"), "{h}");
        // Every colour variable this file names is defined by both themes.
        let code = &SRC[..SRC.find("#[cfg(test)]").expect("tests")];
        let mut used: Vec<&str> = code
            .split("var(--")
            .skip(1)
            .map(|s| &s[..s.find(')').expect("close")])
            .collect();
        used.sort_unstable();
        used.dedup();
        assert!(!used.is_empty());
        for selector in [".theme-dark {", ".theme-light {"] {
            let from = CSS.find(selector).expect(selector);
            let block = &CSS[from..from + CSS[from..].find('}').expect("end")];
            for v in &used {
                assert!(block.contains(&format!("--{v}:")), "--{v} in {selector}");
            }
        }
    }

    #[test]
    fn a_cut_form_says_so_once_and_a_form_screen_draws_the_form() {
        use crate::plugin_tab::{State, TabArea};
        use ahw_core::plugin_tab::{TabBody, TabView};
        #[derive(Clone, PartialEq, Props)]
        struct P {
            view: TabView,
        }
        #[allow(non_snake_case)]
        fn Area(p: P) -> Element {
            rsx! { TabArea { title: "Đơn", state: State::Ready(p.view), on_retry: |()| {}, on_action: |_| {} } }
        }
        let mut f = form_of(vec![field(
            "a",
            FieldKind::Text,
            FieldValue::Text("x".into()),
        )]);
        f.truncated = true;
        let view = TabView {
            body: TabBody::Form(f),
            actions: vec![],
            truncated: true,
        };
        let mut dom = VirtualDom::new_with_props(Area, P { view });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("data-role=\"plugin-form\""), "{h}");
        assert_eq!(count(&h, "Đã ẩn bớt"), 1, "{h}");
        assert!(!h.contains("plugin-tab-truncated"), "{h}");
    }
}
