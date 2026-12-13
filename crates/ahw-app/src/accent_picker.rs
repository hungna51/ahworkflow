//! The free accent picker of the Appearance page (saturation/brightness field, hue bar, HEX box
//! and the named swatches), laid out like card #479 of lucianlabs.dev/uxui-prompt (MIT).

use dioxus::prelude::*;

use crate::settings::{ACCENTS, Edit, accent_rgb, hex_of, parse_hex};
use crate::strings::t;
use ahw_core::settings::Theme;

/// Hue 0..360, saturation 0..1, value 0..1.
type Hsv = (f64, f64, f64);

pub fn hsv_to_rgb((h, s, v): Hsv) -> [u8; 3] {
    let f = |n: f64| {
        let k = (n + h / 60.0) % 6.0;
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [f(5.0), f(3.0), f(1.0)].map(|x| (x * 255.0).round() as u8)
}

pub fn rgb_to_hsv([r, g, b]: [u8; 3]) -> Hsv {
    let [r, g, b] = [r, g, b].map(|x| f64::from(x) / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d) % 6.0
    } else if mx == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (
        (h * 60.0 + 360.0) % 360.0,
        if mx == 0.0 { 0.0 } else { d / mx },
        mx,
    )
}

/// Text colour that reads on `rgb`.
pub fn fg_on([r, g, b]: [u8; 3]) -> &'static str {
    let y = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
    if y > 153.0 { "#0f1115" } else { "#ffffff" }
}

/// Which bar the mouse is dragging.
#[derive(Clone, Copy, PartialEq)]
enum Grab {
    Field,
    Hue,
}

const W: f64 = 272.0;
const FIELD_H: f64 = 144.0;

#[component]
pub fn AccentPicker(accent: String, theme: Theme, on_change: EventHandler<Edit>) -> Element {
    let saved = rgb_to_hsv(accent_rgb(theme, &accent));
    // Shown while the mouse is down, so the bars follow it before anything is written.
    let mut live = use_signal(|| None::<Hsv>);
    let mut grab = use_signal(|| None::<Grab>);
    let mut text = use_signal(|| None::<String>);
    let mut bad = use_signal(|| false);
    let (h, s, v) = live().unwrap_or(saved);
    let rgb = hsv_to_rgb((h, s, v));
    let hex = hex_of(rgb);

    let mut set = move |g: Grab, x: f64, y: f64| {
        let (h, s, v) = live().unwrap_or(saved);
        live.set(Some(match g {
            Grab::Field => (
                h,
                (x / W).clamp(0.0, 1.0),
                1.0 - (y / FIELD_H).clamp(0.0, 1.0),
            ),
            Grab::Hue => ((x / W).clamp(0.0, 1.0) * 360.0, s, v),
        }));
    };
    let mut end = move || {
        grab.set(None);
        if let Some(c) = live.take() {
            on_change.call(Edit::Custom(hsv_to_rgb(c)));
        }
    };
    // Arrow keys on a handle: 1 step, 10 with Shift.
    let nudge = move |g: Grab, e: KeyboardEvent| {
        let step = if e.modifiers().shift() { 0.1 } else { 0.01 };
        let (dx, dy) = match e.key() {
            Key::ArrowLeft => (-step, 0.0),
            Key::ArrowRight => (step, 0.0),
            Key::ArrowUp => (0.0, step),
            Key::ArrowDown => (0.0, -step),
            _ => return,
        };
        e.prevent_default();
        let (h, s, v) = saved;
        let c = match g {
            Grab::Field => (h, (s + dx).clamp(0.0, 1.0), (v + dy).clamp(0.0, 1.0)),
            Grab::Hue => ((h + dx * 360.0).rem_euclid(360.0), s, v),
        };
        on_change.call(Edit::Custom(hsv_to_rgb(c)));
    };

    let hue_color = hex_of(hsv_to_rgb((h, 1.0, 1.0)));
    let handle = "pointer-events-none absolute -ml-2.5 -mt-2.5 h-5 w-5 rounded-full shadow-[0_0_0_3px_#fff,0_0_0_4px_rgba(0,0,0,.18),0_4px_10px_rgba(0,0,0,.35)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--accent-c)] focus-visible:ring-offset-2";
    let shown = text().unwrap_or_else(|| hex.trim_start_matches('#').to_uppercase());
    rsx! {
        fieldset { "data-role": "accent",
            legend { class: "mb-2 text-[var(--text-muted)]", {t("settings.accent")} }
            div { class: "w-fit rounded-2xl border border-[var(--border-c)] bg-[var(--surface)] p-3.5 shadow",
                style: "width: {W + 28.0}px",
                "data-role": "picker-picker",
                div {
                    class: "relative h-36 cursor-crosshair select-none rounded-xl",
                    style: "background: linear-gradient(0deg,#000,rgba(0,0,0,0)),linear-gradient(90deg,#fff,{hue_color})",
                    "data-role": "picker-field",
                    onmousedown: move |e| {
                        grab.set(Some(Grab::Field));
                        let p = e.element_coordinates();
                        set(Grab::Field, p.x, p.y);
                    },
                    onmousemove: move |e| {
                        if grab() == Some(Grab::Field) {
                            let p = e.element_coordinates();
                            set(Grab::Field, p.x, p.y);
                        }
                    },
                    onmouseup: move |_| end(),
                    onmouseleave: move |_| end(),
                    span {
                        class: handle,
                        style: "left: {s * 100.0}%; top: {(1.0 - v) * 100.0}%; background: {hex}",
                        role: "slider",
                        tabindex: "0",
                        "aria-label": t("accent.field"),
                        "aria-valuetext": "{(s * 100.0).round()}% / {(v * 100.0).round()}%",
                        onkeydown: move |e| nudge(Grab::Field, e),
                    }
                }
                div {
                    class: "relative mt-3.5 h-3.5 cursor-pointer select-none rounded-[7px]",
                    style: "background: linear-gradient(90deg,#f00,#ff0 16.67%,#0f0 33.33%,#0ff 50%,#00f 66.67%,#f0f 83.33%,#f00)",
                    "data-role": "picker-hue",
                    onmousedown: move |e| {
                        grab.set(Some(Grab::Hue));
                        set(Grab::Hue, e.element_coordinates().x, 0.0);
                    },
                    onmousemove: move |e| {
                        if grab() == Some(Grab::Hue) {
                            set(Grab::Hue, e.element_coordinates().x, 0.0);
                        }
                    },
                    onmouseup: move |_| end(),
                    onmouseleave: move |_| end(),
                    span {
                        class: handle,
                        style: "left: {h / 360.0 * 100.0}%; top: 50%; background: {hue_color}",
                        role: "slider",
                        tabindex: "0",
                        "aria-label": t("accent.hue"),
                        "aria-valuemin": "0",
                        "aria-valuemax": "360",
                        "aria-valuenow": "{h.round()}",
                        onkeydown: move |e| nudge(Grab::Hue, e),
                    }
                }
                div { class: "mt-3.5 flex items-center gap-2",
                    span {
                        class: "grid h-8 w-11 shrink-0 place-items-center rounded-[10px] text-sm font-extrabold",
                        style: "background: {hex}; color: {fg_on(rgb)}",
                        role: "img",
                        "aria-label": t("accent.preview"),
                        "data-role": "picker-preview",
                        "Aa"
                    }
                    label {
                        class: if bad() { "relative min-w-0 flex-1 text-[var(--err)]" } else { "relative min-w-0 flex-1" },
                        span { class: "pointer-events-none absolute left-2 top-1/2 -mt-2 text-[var(--text-muted)]", "aria-hidden": "true", "#" }
                        input {
                            class: if bad() {
                                "h-8 w-full rounded-[10px] border border-[var(--err)] bg-[var(--surface-2)] pl-5 pr-1 font-mono text-[13px] uppercase text-[var(--text)] focus-visible:outline-none"
                            } else {
                                "h-8 w-full rounded-[10px] border border-[var(--border-c)] bg-[var(--surface-2)] pl-5 pr-1 font-mono text-[13px] uppercase text-[var(--text)] focus-visible:border-[var(--accent-c)] focus-visible:outline-none"
                            },
                            r#type: "text",
                            maxlength: "7",
                            spellcheck: "false",
                            autocomplete: "off",
                            "aria-label": t("accent.hex"),
                            "data-role": "picker-hex",
                            value: "{shown}",
                            oninput: move |e| {
                                bad.set(false);
                                text.set(Some(e.value()));
                            },
                            onchange: move |e| {
                                match parse_hex(&e.value()) {
                                    Some(c) => {
                                        bad.set(false);
                                        text.set(None);
                                        on_change.call(Edit::Custom(c));
                                    }
                                    None => bad.set(true),
                                }
                            },
                        }
                    }
                    div { class: "flex gap-[7px]", "data-role": "picker-swatches",
                        for (name, dark, light) in ACCENTS {
                            button {
                                key: "{name}",
                                class: "h-5 w-5 rounded-full transition-transform hover:scale-110 active:scale-90 aria-pressed:ring-2 aria-pressed:ring-[var(--text)] aria-pressed:ring-offset-2 aria-pressed:ring-offset-[var(--surface)]",
                                r#type: "button",
                                title: crate::settings::accent_label(name),
                                "aria-label": crate::settings::accent_label(name),
                                "aria-pressed": if accent == name { "true" } else { "false" },
                                "data-role": "accent-{name}",
                                style: if theme == Theme::Dark { "background-color: {dark}" } else { "background-color: {light}" },
                                onclick: move |_| {
                                    text.set(None);
                                    bad.set(false);
                                    on_change.call(Edit::Accent(name));
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_round_trips_through_rgb() {
        for c in [
            [255, 90, 95],
            [22, 199, 132],
            [47, 128, 237],
            [0, 0, 0],
            [255, 255, 255],
            [128, 128, 128],
        ] {
            assert_eq!(hsv_to_rgb(rgb_to_hsv(c)), c);
        }
        assert_eq!(hsv_to_rgb((0.0, 1.0, 1.0)), [255, 0, 0]);
        assert_eq!(hsv_to_rgb((120.0, 1.0, 1.0)), [0, 255, 0]);
    }

    #[test]
    fn text_colour_reads_on_light_and_dark() {
        assert_eq!(fg_on([255, 255, 0]), "#0f1115");
        assert_eq!(fg_on([20, 30, 120]), "#ffffff");
    }
}
