//! A picture of a question (G19 13a): shown through `<img>` only, with its source line under it.
//! A click or Enter enlarges it; Esc closes the enlarged one and goes no further, so the
//! question stays.

use std::sync::Arc;

use ahw_core::assistant::ask::Picture;
use dioxus::prelude::*;

use crate::strings::t;

/// The picture itself, or why there is none.
#[component]
pub fn Shown(
    picture: Picture,
    /// Its `data:` address; none when it could not be loaded or its file is gone.
    url: Option<Arc<str>>,
    /// The small one beside an option.
    #[props(default)]
    small: bool,
) -> Element {
    let mut big = use_signal(|| false);
    let mut opener = use_signal(|| None::<std::rc::Rc<MountedData>>);
    let close = move || {
        big.set(false);
        if let Some(button) = opener.peek().clone() {
            spawn(async move {
                let _ = button.set_focus(true).await;
            });
        }
    };
    let mut shut = close;
    let mut escape = close;
    let alt = picture.alt.clone();
    let Some(url) = url else {
        let why = picture
            .error
            .clone()
            .unwrap_or_else(|| t("assistant.picture_missing").to_owned());
        return rsx! {
            p { class: "min-w-0 break-words rounded-md border border-dashed border-[var(--border-c)] px-2 py-1 text-xs text-[var(--text-muted)]", "data-role": "picture-error",
                {t("assistant.picture_failed").replace("{alt}", &alt).replace("{why}", &why)}
            }
        };
    };
    let zoom = t("assistant.picture_zoom").replace("{alt}", &alt);
    let marks = picture.marks().unwrap_or_default();
    // A marked picture's box is the picture itself, so the outlines fall where they should.
    let size = match (small, marks.is_empty()) {
        (true, true) => "block h-20 w-28 object-contain",
        (true, false) => "block max-h-20 max-w-28 object-contain",
        _ => "block max-h-48 max-w-full object-contain",
    };
    let source = picture.source.clone().unwrap_or_default();
    rsx! {
        figure { class: "flex min-w-0 flex-col items-start gap-0.5",
            button {
                class: "max-w-full cursor-zoom-in overflow-hidden rounded-md border border-[var(--border-c)] bg-white",
                r#type: "button",
                "data-role": "picture-open",
                "aria-label": zoom.clone(),
                title: zoom,
                onmounted: move |e| opener.set(Some(e.data())),
                onclick: move |_| big.set(true),
                Marked { marks: marks.clone(), img { class: size, src: "{url}", alt: alt.clone() } }
            }
            figcaption { class: if small { "w-28 break-words text-xs text-[var(--text-muted)]" } else { "break-words text-xs text-[var(--text-muted)]" },
                {source}
            }
        }
        if big() {
            div {
                class: "fixed inset-0 z-50 flex cursor-zoom-out flex-col items-center justify-center gap-3 bg-black/80 p-4",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": alt.clone(),
                "data-role": "picture-zoom",
                tabindex: "-1",
                onclick: move |_| shut(),
                // No key reaches the card underneath; Tab stays on the one button.
                onkeydown: move |e: KeyboardEvent| {
                    e.stop_propagation();
                    if e.key() == Key::Escape {
                        escape();
                    } else if e.key() == Key::Tab {
                        e.prevent_default();
                    }
                },
                Marked { marks, img { class: "block max-h-[85vh] max-w-full rounded-md bg-white object-contain", src: "{url}", alt: alt.clone() } }
                button {
                    class: "rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    "data-role": "picture-close",
                    onmounted: |e| async move { let _ = e.set_focus(true).await; },
                    {t("assistant.picture_close")}
                }
            }
        }
    }
}

/// A picture with a red outline over each of `marks`, placed by fractions so it scales along.
#[component]
fn Marked(marks: Vec<[f64; 4]>, children: Element) -> Element {
    rsx! {
        span { class: "relative inline-block max-w-full align-top",
            {children}
            for (i, [x, y, w, h]) in marks.into_iter().enumerate() {
                span {
                    key: "{i}",
                    class: "pointer-events-none absolute rounded-sm border-2 border-[var(--err)]",
                    style: "left:{x * 100.0:.2}%;top:{y * 100.0:.2}%;width:{w * 100.0:.2}%;height:{h * 100.0:.2}%",
                    "aria-hidden": "true",
                    "data-role": "picture-mark",
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(mark: Option<serde_json::Value>, small: bool) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            picture: Picture,
            small: bool,
        }
        fn app(p: P) -> Element {
            rsx! { Shown { picture: p.picture, url: Some(Arc::from("data:x")), small: p.small } }
        }
        let picture = Picture {
            mark,
            alt: "x".into(),
            ..Picture::default()
        };
        let mut dom = VirtualDom::new_with_props(app, P { picture, small });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn marks_are_drawn_over_the_picture_by_fractions() {
        let mark = serde_json::json!([[0.1, 0.25, 0.5, 0.5], [0, 0, 1, 1]]);
        for small in [false, true] {
            let html = render(Some(mark.clone()), small);
            assert_eq!(html.matches("picture-mark").count(), 2, "{html}");
            assert!(
                html.contains("left:10.00%;top:25.00%;width:50.00%;height:50.00%"),
                "{html}"
            );
            assert!(!html.contains("h-20 w-28"), "{html}");
        }
        assert!(!render(None, false).contains("picture-mark"));
        assert!(render(None, true).contains("h-20 w-28"));
    }
}
