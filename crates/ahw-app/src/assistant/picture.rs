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
                img {
                    class: if small { "h-20 w-28 object-contain" } else { "max-h-48 max-w-full object-contain" },
                    src: "{url}",
                    alt: alt.clone(),
                }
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
                img { class: "max-h-[85vh] max-w-full rounded-md bg-white object-contain", src: "{url}", alt: alt.clone() }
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
