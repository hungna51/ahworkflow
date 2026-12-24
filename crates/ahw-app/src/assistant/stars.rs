//! The small stars of the assistant (G19 item 70): round the chat box while the AI runs, and a
//! burst when a message goes or the effort reaches its top. The motion is CSS (`ahw-orbit`,
//! `ahw-burst`), so nothing here runs while it moves; it is off under reduced motion.

use dioxus::prelude::*;

const ORBIT: usize = 22;
const RAYS: usize = 16;
const TWINKLES: usize = 8;

/// The same scattered number in 0..1 every time, so a redraw does not move the stars.
fn scatter(i: usize, n: usize) -> f64 {
    let v = 43758.5453 * ((i as f64 + 1.0) * 12.9898 + 78.233 * n as f64).sin();
    v - v.floor()
}

/// The border of the chat box with the stars travelling along it; its parent is `relative`.
pub fn orbit() -> Element {
    rsx! {
        div { class: "ahw-orbit", "aria-hidden": "true", "data-role": "orbit",
            for i in 0..ORBIT {
                i {
                    key: "{i}",
                    style: format!(
                        "opacity:{:.2};transform:scale({:.2});animation-delay:{:.4}s",
                        0.55 + 0.45 * scatter(i, 23),
                        0.6 + 0.5 * scatter(i, 21),
                        // On the steps of the animation, so all move in the same 30 frames a second.
                        -(270.0 * (i as f64 + 0.8 * scatter(i, 19)) / ORBIT as f64).round() / 30.0,
                    ),
                }
            }
        }
    }
}

/// Dots that fly out once from a point at `style`; `n` counts the bursts, 0 draws nothing.
pub fn burst(n: u32, style: &'static str) -> Element {
    if n == 0 {
        return rsx! {};
    }
    rsx! {
        // A new key makes a new element, so the animation plays again.
        span { key: "burst-{n}", class: "ahw-burst", style, "aria-hidden": "true",
            for i in 0..RAYS {
                i {
                    key: "{i}",
                    style: {
                        let turn = i as f64 / RAYS as f64 * std::f64::consts::TAU + scatter(i, 5) * 0.3;
                        let far = 22.0 + 14.0 * scatter(i, 6);
                        format!("--x:{:.1}px;--y:{:.1}px", turn.cos() * far, turn.sin() * far)
                    },
                }
            }
        }
    }
}

/// The stars inside the full slider.
pub fn twinkles() -> Element {
    rsx! {
        for i in 0..TWINKLES {
            i {
                key: "{i}",
                class: "ahw-twinkle",
                style: format!(
                    "left:{:.1}%;top:{:.1}%;animation-duration:{:.2}s;animation-delay:{:.4}s",
                    4.0 + 92.0 * scatter(i, 14),
                    18.0 + 60.0 * scatter(i, 15),
                    1.4 + 1.8 * scatter(i, 16),
                    -3.0 * scatter(i, 17),
                ),
            }
        }
    }
}
