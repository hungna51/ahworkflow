//! Taking an order off the list of those that run and wait, and marking it complete on Lists
//! (G24): the buttons of a line, their menu, and what is asked before something is lost.

use ahw_core::order_sync::completed;
use dioxus::prelude::*;

use super::chay::{Spot, TaskNow};
use super::don::{Go, Group, Row};
use crate::order_ai::service::Intake;
use crate::strings::t;

/// What the menu does with an order.
#[derive(Clone)]
pub struct Drops {
    /// `None` when the AI of the orders did not start.
    pub intake: Option<Intake>,
    /// A match of the list, by its id, is not to be run.
    pub drop_match: Callback<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Complete,
    Drop,
}

/// The menu of a line; empty when it has none (items 4 to 6 and 15).
pub fn choices(row: &Row) -> Vec<What> {
    let of_order = matches!(row.task.spot, Spot::Order(_));
    if row.group == Group::Runs || !of_order && row.task.fire().is_none() {
        return Vec::new();
    }
    let over = (row.task.status.as_ref()).is_some_and(|now| completed(now) == *now);
    if of_order && !over {
        vec![What::Complete, What::Drop]
    } else {
        vec![What::Drop]
    }
}

/// A choice that waits for a yes, and the id of the button it came from.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    row: Row,
    what: What,
    from: String,
}

/// The buttons at the end of the lines, and what came of them.
#[derive(Clone, Copy, PartialEq)]
pub struct Desk {
    asked: Signal<Option<Asked>>,
    /// The last result, and whether it went wrong.
    said: Signal<Option<(String, bool)>>,
    busy: Signal<bool>,
    /// Runs [`go`] as work of the list: the question and the line that ask for it go away before
    /// it ends, and their own work would end with them.
    start: Callback<Start>,
}

/// The line, the status the user agreed to replace, and what does it.
type Start = (Row, Option<Vec<String>>, Option<Drops>);

pub fn use_desk() -> Desk {
    let asked = use_signal(|| None);
    let said = use_signal(|| None);
    let busy = use_signal(|| false);
    let start = use_callback(move |start| go(said, busy, start));
    Desk {
        asked,
        said,
        busy,
        start,
    }
}

/// Gives the focus to `first`, else to the first order, when what had it is gone.
fn refocus(first: &str) {
    document::eval(&format!(
        "setTimeout(() => {{ const at = document.activeElement; \
         if (!at || at === document.body) \
         (document.getElementById('{first}') || document.querySelector('.qt-task'))?.focus(); }}, 60)"
    ));
}

impl Desk {
    fn pick(mut self, what: What, row: Row, from: String, drops: Option<Drops>) {
        if *self.busy.peek() {
            return;
        }
        if what == What::Drop && row.task.lost.is_empty() {
            self.start.call((row, None, drops));
        } else {
            self.said.set(None);
            self.asked.set(Some(Asked { row, what, from }));
        }
    }
}

/// Takes the line off the list; first marks its order complete when `shown`, the status the
/// user agreed to replace, is there.
fn go(mut said: Signal<Option<(String, bool)>>, mut busy: Signal<bool>, start: Start) {
    let (row, shown, drops) = start;
    let name = row.task.live.name.clone();
    let mut lines = try_consume_context::<TaskNow>().map(|l| l.0);
    if let Some(id) = row.task.fire() {
        if let Some(d) = drops {
            d.drop_match.call(id.to_owned());
        }
        said.set(Some((t("qt.drop_done").replace("{code}", &name), false)));
        refocus("");
        return;
    }
    let Spot::Order(key) = row.task.spot.clone() else {
        return;
    };
    let Some(intake) = drops.and_then(|d| d.intake) else {
        said.set(Some((t("order.ai.no_tools").to_owned(), true)));
        return;
    };
    busy.set(true);
    let marks = shown.is_some();
    if marks {
        let words = t("qt.complete_busy").replace("{code}", &name);
        said.set(Some((words, false)));
    }
    spawn(async move {
        let work = move || {
            if let Some(shown) = shown {
                (intake.complete(&key, &shown)).map_err(|e| ("qt.complete_failed", e))?;
            }
            (intake.drop_order(&key)).map_err(|e| ("qt.drop_failed", e))
        };
        let done = (tokio::task::spawn_blocking(work).await)
            .unwrap_or_else(|e| Err(("qt.drop_failed", e.to_string())));
        let (words, wrong) = match done {
            Ok(()) => {
                // The next look, within two seconds, no longer lists it.
                if let Some(lines) = &mut lines {
                    lines.write().retain(|l| l.id != row.task.id);
                }
                let words = if marks {
                    "qt.complete_done"
                } else {
                    "qt.drop_done"
                };
                (t(words).to_owned(), false)
            }
            Err((words, why)) => (t(words).replace("{why}", &why), true),
        };
        said.set(Some((words.replace("{code}", &name), wrong)));
        busy.set(false);
        refocus("");
    });
}

fn icon(what: What) -> &'static str {
    match what {
        What::Complete => "M5 12.5l4.5 4.5L19 7.5",
        What::Drop => "M6 6l12 12M18 6L6 18",
    }
}

fn label(what: What) -> &'static str {
    match what {
        What::Complete => t("qt.complete"),
        What::Drop => t("qt.off"),
    }
}

/// The buttons of a line: one frame, the same size on every line.
#[component]
pub fn Buttons(row: Row, at: String, desk: Desk) -> Element {
    let drops = try_use_context::<Drops>();
    let choices = choices(&row);
    if row.task.spot == Spot::None && choices.is_empty() {
        return rsx! {};
    }
    let name = &row.task.live.name;
    let (button, menu) = (format!("qt-more-{at}"), format!("qt-menu-{at}"));
    let keys = {
        let menu = menu.clone();
        move |e: KeyboardEvent| {
            let by = match e.key() {
                Key::ArrowDown => 1,
                Key::ArrowUp => -1,
                Key::Tab => 0,
                _ => return,
            };
            e.prevent_default();
            document::eval(&format!(
                "const menu = document.getElementById('{menu}'); \
                 const all = [...menu.querySelectorAll('button')]; \
                 const to = all.indexOf(document.activeElement) + {by}; \
                 if ({by}) all[(to + all.length) % all.length].focus(); else menu.hidePopover();"
            ));
        }
    };
    rsx! {
        div { class: "qt-nut",
            Go { row: row.clone(), small: true }
            if !choices.is_empty() {
                button {
                    id: "{button}",
                    class: "more",
                    r#type: "button",
                    title: t("qt.more"),
                    "aria-label": t("qt.more_of").replace("{name}", name),
                    "aria-haspopup": "menu",
                    "popovertarget": "{menu}",
                    "data-role": "qt-more",
                    svg { view_box: "0 0 16 16", "aria-hidden": "true",
                        for x in ["3", "8", "13"] {
                            circle { cx: x, cy: "8", r: "1.4" }
                        }
                    }
                }
            }
        }
        if !choices.is_empty() {
            // The browser opens and closes it, and gives the focus back.
            ul {
                id: "{menu}",
                class: "qt-menu",
                "popover": "auto",
                role: "menu",
                "aria-label": t("qt.more_of").replace("{name}", name),
                onkeydown: keys,
                for (i, what) in choices.into_iter().enumerate() {
                    li { key: "{i}", role: "none",
                        button {
                            r#type: "button",
                            role: "menuitem",
                            autofocus: i == 0,
                            "popovertarget": "{menu}",
                            "popovertargetaction": "hide",
                            "data-role": match what {
                                What::Complete => "qt-complete",
                                What::Drop => "qt-off",
                            },
                            onclick: {
                                let (row, from, drops) = (row.clone(), button.clone(), drops.clone());
                                move |_| desk.pick(what, row.clone(), from.clone(), drops.clone())
                            },
                            svg { view_box: "0 0 24 24", "aria-hidden": "true", path { d: icon(what) } }
                            {label(what)}
                        }
                    }
                }
            }
        }
    }
}

/// What the last choice came to, under the list; and the question that waits for a yes.
#[component]
pub fn Said(desk: Desk) -> Element {
    let said = desk.said.read().clone();
    rsx! {
        p {
            class: if said.as_ref().is_some_and(|s| s.1) { "qt-said qt-e" } else { "qt-said" },
            role: "status",
            "data-role": "qt-said",
            if let Some((words, _)) = &said {
                {words.as_str()}
            }
        }
        if let Some(asked) = (desk.asked)() {
            Question { asked, desk }
        }
    }
}

#[component]
fn Question(asked: Asked, desk: Desk) -> Element {
    let drops = try_use_context::<Drops>();
    let Asked { row, what, from } = asked;
    let marks = what == What::Complete;
    // Known from the last look at Lists, else read now.
    let mut status = use_signal(|| row.task.status.clone().map(Ok));
    use_hook(|| {
        let spot = row.task.spot.clone();
        let intake = drops.as_ref().and_then(|d| d.intake.clone());
        if let (true, None, Spot::Order(key)) = (marks, &*status.peek(), spot) {
            spawn(async move {
                let read = tokio::task::spawn_blocking(move || {
                    let intake = intake.ok_or_else(|| t("order.ai.no_tools").to_owned())?;
                    intake.statuses(&key)
                });
                let read = read.await.unwrap_or_else(|e| Err(e.to_string()));
                status.set(Some(read));
            });
        }
    });
    let shown = status.read().clone();
    let known = shown.as_ref().and_then(|s| s.as_ref().ok()).cloned();
    let title = if marks {
        t("qt.complete_ask")
    } else {
        t("qt.drop_ask")
    };
    let words = |all: &[String]| {
        if all.is_empty() {
            t("qt.status_none").to_owned()
        } else {
            all.join(", ")
        }
    };
    let leave = {
        let from = from.clone();
        move || {
            { desk }.asked.set(None);
            refocus(&from);
        }
    };
    let ready = !marks || known.is_some();
    let yes = {
        let (row, known) = (row.clone(), known.clone());
        move |_| {
            { desk }.asked.set(None);
            let shown = known.clone().filter(|_| marks);
            desk.start.call((row.clone(), shown, drops.clone()));
        }
    };
    let keys = {
        let leave = leave.clone();
        move |e: KeyboardEvent| match e.key() {
            Key::Escape => {
                e.stop_propagation();
                leave();
            }
            // Two buttons: the focus goes from one to the other.
            Key::Tab => {
                e.prevent_default();
                document::eval(
                    "const all = [...document.querySelectorAll('.qt-ask button:not(:disabled)')]; \
                     all[(all.indexOf(document.activeElement) + 1) % all.length]?.focus();",
                );
            }
            _ => {}
        }
    };
    rsx! {
        div { class: "qt-back", onkeydown: keys,
            div {
                class: "qt-ask",
                role: "alertdialog",
                "aria-modal": "true",
                "aria-labelledby": "qt-ask-title",
                "data-role": "qt-ask",
                h2 { id: "qt-ask-title", {title.replace("{code}", &row.task.live.name)} }
                if marks {
                    dl {
                        dt { {t("qt.status_now")} }
                        dd {
                            match &shown {
                                None => rsx! { {t("qt.status_reading")} },
                                Some(Ok(now)) => rsx! { {words(now)} },
                                Some(Err(why)) => rsx! { span { class: "qt-e", {why.as_str()} } },
                            }
                        }
                        dt { {t("qt.status_new")} }
                        dd { b { {completed(&known.unwrap_or_default()).join(", ")} } }
                    }
                    p { {t("qt.complete_note")} }
                }
                for lost in row.task.lost.iter() {
                    p { key: "{lost}", {crate::strings::try_t(lost).unwrap_or_default()} }
                }
                div { class: "qt-ask-act",
                    button {
                        r#type: "button",
                        "data-role": "qt-ask-no",
                        onmounted: |e| async move {
                            let _ = e.set_focus(true).await;
                        },
                        onclick: move |_| leave(),
                        {t("qt.drop_keep")}
                    }
                    button {
                        class: "qt-main",
                        r#type: "button",
                        "data-role": "qt-ask-yes",
                        disabled: !ready,
                        onclick: yes,
                        {label(what)}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::super::chay::{Phase, Task, Track, add_matches};
    use super::*;
    use ahw_core::quy_trinh::dieu_kien::{Fire, Why};

    fn line(group: Group, spot: Spot, phase: Phase, lost: &[&'static str]) -> Row {
        let task = Task {
            lost: lost.to_vec(),
            ..Task::new("C1".into(), Track::default(), spot, phase)
        };
        Row {
            task,
            group,
            process: "Làm đơn".into(),
            step: None,
            words: "Bước 2".into(),
        }
    }

    fn order() -> Spot {
        Spot::Order("[\"teams\",\"S\",\"1\"]".into())
    }

    fn matched() -> Row {
        let fire = Fire {
            id: "f1".into(),
            process: "Làm đơn".into(),
            skill: "s".into(),
            auto: false,
            orders: vec![("k".into(), "C2".into())],
            per_order: true,
            why: Why::Match,
        };
        let mut all = Vec::new();
        add_matches(&mut all, [&fire], |_, _| false, None);
        Row {
            task: all.remove(0),
            ..line(Group::Yours, Spot::None, Phase::Ended, &[])
        }
    }

    #[test]
    fn g24_06_each_line_offers_what_can_be_done_with_it() {
        use What::{Complete, Drop};
        let of = |group, spot| choices(&line(group, spot, Phase::Ended, &[]));
        assert_eq!(of(Group::Yours, order()), [Complete, Drop]);
        assert_eq!(of(Group::Waits, order()), [Complete, Drop]);
        assert_eq!(of(Group::Runs, order()), []);
        assert_eq!(of(Group::Yours, Spot::Chat("c".into())), []);
        assert_eq!(of(Group::Waits, Spot::None), []);
        assert_eq!(choices(&matched()), [Drop]);
        let with = |status: &[&str]| {
            let mut r = line(Group::Yours, order(), Phase::Ended, &[]);
            r.task.status = Some(status.iter().map(|s| (*s).to_owned()).collect());
            choices(&r)
        };
        assert_eq!(with(&["Đã hoàn thành", "Đã nhập giá"]), [Drop]);
        assert_eq!(with(&["Đã hoàn thành", "Đang sửa"]), [Complete, Drop]);
        assert_eq!(with(&["Đang triển khai"]), [Complete, Drop]);
    }

    thread_local! {
        static LINE: RefCell<Option<Row>> = const { RefCell::new(None) };
        static DROPPED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn page(row: Row) -> crate::hands::Page {
        fn app() -> Element {
            use_context_provider(|| Drops {
                intake: None,
                drop_match: Callback::new(|id| DROPPED.with(|d| d.borrow_mut().push(id))),
            });
            let desk = use_desk();
            let row = LINE.with(|l| l.borrow().clone()).unwrap();
            rsx! {
                Buttons { row, at: "0-0", desk }
                Said { desk }
            }
        }
        LINE.with(|l| *l.borrow_mut() = Some(row));
        crate::hands::Page::new(app)
    }

    #[test]
    fn g24_06_nothing_is_asked_when_nothing_is_lost() {
        // The service is not there in this test, so the answer says so; no question came first.
        let mut p = page(line(Group::Yours, order(), Phase::Ended, &[]));
        p.press("qt-off");
        assert!(!p.html().contains("qt-ask") && p.html().contains(t("order.ai.no_tools")));

        let mut p = page(matched());
        assert!(p.html().contains("qt-task-run") && !p.html().contains("qt-complete"));
        p.press("qt-off");
        assert!(p.html().contains("Đã bỏ C2 khỏi danh sách."));
        assert_eq!(DROPPED.with(|d| d.take()), ["f1"]);
    }

    #[test]
    fn g24_06_what_is_lost_is_told_before_it_goes() {
        for lost in [
            "qt.lose_card",
            "qt.lose_check",
            "qt.lose_queued",
            "qt.lose_send",
            "qt.lose_turn",
        ] {
            let mut p = page(line(Group::Yours, order(), Phase::Ended, &[lost]));
            p.press("qt-off");
            let asked = p.html();
            assert!(asked.contains("Bỏ đơn C1 khỏi danh sách?"), "{asked}");
            assert!(
                asked.contains(crate::strings::try_t(lost).unwrap()),
                "{lost}"
            );
            p.press("qt-ask-no");
            assert!(!p.html().contains("qt-ask-yes"));
            assert!(!p.html().contains(t("order.ai.no_tools")), "left alone");
            p.press("qt-off");
            p.press("qt-ask-yes");
            assert!(p.html().contains(t("order.ai.no_tools")));
        }
    }

    #[test]
    fn g24_06_complete_always_asks_with_the_old_and_the_new_status() {
        let mut row = line(Group::Yours, order(), Phase::Ended, &["qt.lose_send"]);
        row.task.status = Some(vec!["Đã nhập giá".into(), "Đang sửa".into()]);
        let mut p = page(row);
        p.press("qt-complete");
        let asked = p.html();
        for words in [
            "Đánh dấu đơn C1 đã hoàn thành?",
            "Đã nhập giá, Đang sửa",
            "Đã nhập giá, Đã hoàn thành",
            t("qt.complete_note"),
            t("qt.lose_send"),
        ] {
            assert!(asked.contains(words), "{words}: {asked}");
        }
        p.key("qt-ask-no", Key::Escape);
        assert!(!p.html().contains("qt-ask-yes"));
    }
}
