//! The "Nhật ký thao tác" page of Settings: `actions.jsonl`, newest first, filtered by who and
//! by day, with "Hoàn tác việc này" on the newest step of an open workflow that can still be
//! undone. Undo in the middle of the history waits for G5d2 (g5a-plan.md section 4).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ahw_core::actions::{self, Action, Actor, DayRange, Filter};
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::format::{Display, day_start, fmt_date, fmt_datetime};
use dioxus::prelude::*;

use crate::canvas::draw::{is_fresh, with_editor};
use crate::display::use_display;
use crate::strings::t;

/// The editors of the open canvases, by workflow folder. Owned by the window, so this page can
/// read and undo them while the canvas sits hidden behind Settings.
#[derive(Clone, Default)]
pub struct EditorSlots(pub Rc<RefCell<Vec<(PathBuf, Slot)>>>);

type Slot = Signal<Option<Editor>>;

/// The editor slot of the canvas of `dir`: the window's when it provides [`EditorSlots`], else
/// one of the caller's own. Call it once, in a hook.
pub fn editor_slot(dir: &Path) -> Signal<Option<Editor>> {
    let Some(EditorSlots(slots)) = try_consume_context::<EditorSlots>() else {
        return Signal::new(None);
    };
    if let Some((_, slot)) = slots.borrow().iter().find(|(d, _)| d == dir) {
        return *slot;
    }
    // Owned by the window, not the canvas: a closed tab's history stays, like a hidden one's.
    let slot = Signal::new_in_scope(None, ScopeId::APP);
    slots.borrow_mut().push((dir.to_path_buf(), slot));
    slot
}

/// Whether `ed` holds `dir` as it is on disk and has a step to undo.
pub fn has_step(ed: &Editor, dir: &Path) -> bool {
    ed.history().can_undo() && is_fresh(ed, dir)
}

/// The steps "Hoàn tác việc này" may undo, from `log` (all of it, newest first): for each
/// workflow folder `open` says has a step to undo, its newest line that went well, unless that
/// line is an undo. Every edit of an open editor writes a line, so that line is its top step.
// shortcut: a line lost to a failed log write makes an older one look like the top step; the
// bell warns of it. Map history steps to lines if that matters.
pub fn undoable(log: &[Action], open: impl Fn(&str) -> bool) -> Vec<&Action> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for a in log.iter().filter(|a| a.ok) {
        let Some(folder) = a.target.strip_prefix("workflow/") else {
            continue;
        };
        if seen.contains(&folder) {
            continue;
        }
        seen.push(folder);
        if a.command != "undo" && a.rev_after.is_some() && open(folder) {
            out.push(a);
        }
    }
    out
}

/// Undoes the last step of the editor in `slot`, the same step `Ctrl + Z` on its canvas would.
pub fn undo_step(slot: &mut Option<Editor>, dir: &Path, ctx: Context) -> Result<(), String> {
    with_editor(slot, dir, ctx, true, |ed| ed.undo().map(drop)).map(drop)
}

/// The days that have a row, newest first, each as its 00:00 in `d`.
fn active_days(rows: &[Action], d: &Display) -> Vec<u64> {
    let mut days: Vec<u64> = rows.iter().map(|a| day_start(a.time_ms, d)).collect();
    days.dedup();
    days
}

fn actor_label(by: Actor) -> &'static str {
    match by {
        Actor::User => t("actions.by_user"),
        Actor::Assistant => t("actions.by_assistant"),
    }
}

#[component]
pub fn ActionsPage() -> Element {
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let display = use_display();
    let slots = try_use_context::<EditorSlots>();
    let mut by = use_signal(|| None::<Actor>);
    let mut day = use_signal(|| None::<u64>);
    // Bumped after an undo, so the log is read again with its new line.
    let mut read_again = use_signal(|| 0u32);
    let mut error = use_signal(|| None::<String>);
    read_again();
    let log = actions::log(&ctx);
    let read = |filter: Filter| log.as_ref().map(|l| l.read(&filter)).unwrap_or_default();
    let all = read(Filter::default());
    let days = active_days(&all, &display);
    let rows = read(Filter {
        by: by(),
        days: day().map(|d| DayRange {
            first_ms: d,
            last_ms: d,
            display,
        }),
    });
    // Reading each slot here re-renders the page when its canvas edits.
    let open: Vec<String> = slots.as_ref().map_or_else(Vec::new, |EditorSlots(s)| {
        (s.borrow().iter())
            .filter(|(dir, slot)| slot.read().as_ref().is_some_and(|ed| has_step(ed, dir)))
            .filter_map(|(dir, _)| Some(dir.file_name()?.to_string_lossy().into_owned()))
            .collect()
    });
    let steps = undoable(&all, |f| open.iter().any(|o| o == f));
    let can = rows.iter().map(|a| steps.contains(&a)).collect();
    let targets: Vec<String> = rows.iter().map(|a| a.target.clone()).collect();
    rsx! {
        ActionsTable {
            rows,
            can,
            days,
            by: by(),
            day: day(),
            display,
            error: error(),
            on_by: move |b| by.set(b),
            on_day: move |d| day.set(d),
            on_undo: move |i: usize| {
                let folder = targets.get(i).and_then(|t| t.strip_prefix("workflow/"));
                let found = slots.as_ref().zip(folder).and_then(|(EditorSlots(s), f)| {
                    let s = s.borrow();
                    s.iter().find(|(d, _)| d.file_name().is_some_and(|n| n == f)).cloned()
                });
                if let Some((dir, mut slot)) = found {
                    let done = undo_step(&mut slot.write(), &dir, ctx.clone());
                    error.set(done.err().map(|e| format!("{} {e}", t("actions.undo_error"))));
                }
                read_again += 1;
            },
        }
    }
}

/// The page as drawn: `can[i]` turns on the undo button of `rows[i]`.
#[component]
pub fn ActionsTable(
    rows: Vec<Action>,
    can: Vec<bool>,
    days: Vec<u64>,
    by: Option<Actor>,
    day: Option<u64>,
    display: Display,
    error: Option<String>,
    on_by: EventHandler<Option<Actor>>,
    on_day: EventHandler<Option<u64>>,
    on_undo: EventHandler<usize>,
) -> Element {
    let field =
        "mt-1 block rounded border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1.5";
    let who = match by {
        None => "all",
        Some(Actor::User) => "user",
        Some(Actor::Assistant) => "assistant",
    };
    let cell = "border-b border-[var(--border-c)] px-2 py-1.5 align-top";
    // Body cells: bare when stacked, the table-cell look from 1500px.
    let cell_xl = "min-[1500px]:table-cell min-[1500px]:order-none min-[1500px]:border-b min-[1500px]:border-[var(--border-c)] min-[1500px]:px-2 min-[1500px]:py-1.5 min-[1500px]:align-top";
    rsx! {
        div { class: "flex flex-wrap gap-4", "data-role": "actions-filters",
            label { class: "block", "data-role": "actions-by",
                {t("actions.by")}
                select {
                    class: field,
                    onchange: move |e| on_by.call(match e.value().as_str() {
                        "user" => Some(Actor::User),
                        "assistant" => Some(Actor::Assistant),
                        _ => None,
                    }),
                    for (value, label) in [("all", t("actions.by_all")), ("user", t("actions.by_user")), ("assistant", t("actions.by_assistant"))] {
                        option { key: "{value}", value, selected: who == value, {label} }
                    }
                }
            }
            label { class: "block", "data-role": "actions-day",
                {t("actions.day")}
                select {
                    class: field,
                    onchange: move |e| on_day.call(e.value().parse().ok()),
                    option { value: "", selected: day.is_none(), {t("actions.day_all")} }
                    for d in days {
                        option { key: "{d}", value: "{d}", selected: day == Some(d), {fmt_date(d, &display)} }
                    }
                }
            }
        }
        p { class: "text-[var(--text-muted)]", "data-role": "actions-undo-note", {t("actions.undo_only")} }
        if let Some(e) = error {
            p { class: "text-[var(--err)]", role: "alert", "data-role": "actions-error", {e} }
        }
        if rows.is_empty() {
            p { class: "text-[var(--text-muted)]", "data-role": "actions-empty", {t("actions.empty")} }
        } else {
            div { class: "min-w-0 overflow-x-auto",
                // Below 1500px the rows stack in wrapping flex boxes (time, who and undo on the first
                // line) so no column is squeezed; from 1500px up it is a plain table again.
                table { class: "block w-full text-left min-[1500px]:table", "data-role": "actions-table",
                    thead { class: "sr-only min-[1500px]:not-sr-only min-[1500px]:table-header-group",
                        tr { class: "text-[var(--text-muted)]",
                            for h in ["actions.time", "actions.by", "actions.command", "actions.target", "actions.summary"] {
                                th { key: "{h}", class: cell, scope: "col", {t(h)} }
                            }
                            th { class: cell, scope: "col", span { class: "sr-only", {t("actions.undo")} } }
                        }
                    }
                    tbody { class: "block min-[1500px]:table-row-group",
                        for (i, (a, on)) in rows.into_iter().zip(can.into_iter().chain(std::iter::repeat(false))).enumerate() {
                            tr {
                                key: "{i}",
                                class: "flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-[var(--border-c)] py-2 min-[1500px]:table-row min-[1500px]:border-b-0 min-[1500px]:py-0",
                                "data-role": "action-row",
                                td { class: format!("order-1 whitespace-nowrap {cell_xl}"), {fmt_datetime(a.time_ms, &display)} }
                                td { class: format!("order-2 {cell_xl}"), {actor_label(a.by)} }
                                td { class: format!("order-5 break-words font-mono {cell_xl}"), {a.command} }
                                td { class: format!("order-6 break-words {cell_xl}"), {a.target} }
                                td { class: format!("order-4 basis-full {cell_xl}"),
                                    {a.summary}
                                    if !a.ok {
                                        " "
                                        span { class: "text-[var(--err)]", {t("actions.failed")} }
                                    }
                                }
                                td { class: format!("order-3 ml-auto min-[1500px]:ml-0 {cell_xl}"),
                                    button {
                                        class: "whitespace-nowrap rounded border border-[var(--border-c)] px-2 py-1 hover:bg-[var(--hover-bg)] disabled:opacity-50",
                                        r#type: "button",
                                        "data-role": "action-undo",
                                        disabled: !on,
                                        title: (!on).then(|| t("actions.undo_only")),
                                        onclick: move |_| on_undo.call(i),
                                        {t("actions.undo")}
                                    }
                                }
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

    use ahw_core::actions::ActionLog;
    use ahw_core::command::Command;
    use ahw_core::format::DateFormat;
    use ahw_core::model::Position;
    use ahw_core::registry;
    use ahw_core::types::PortTypes;

    const PLUS7: Display = Display {
        offset_min: 420,
        date: DateFormat::Dmy,
    };
    /// 2026-12-13 23:30 UTC: 06:30 on the 14th at +07:00.
    const LATE: u64 = 1_797_204_600_000;

    fn act(time_ms: u64, by: Actor, command: &str, target: &str, summary: &str) -> Action {
        Action {
            time_ms,
            ..Action::now(by, command, target, summary)
        }
    }

    #[component]
    fn Table(rows: Vec<Action>, can: Vec<bool>, days: Vec<u64>, day: Option<u64>) -> Element {
        rsx! {
            ActionsTable { rows, can, days, by: None, day, display: PLUS7, error: None,
                on_by: |_| {}, on_day: |_| {}, on_undo: |_| {} }
        }
    }

    fn html(rows: Vec<Action>, can: Vec<bool>, days: Vec<u64>, day: Option<u64>) -> String {
        let props = TableProps {
            rows,
            can,
            days,
            day,
        };
        let mut dom = VirtualDom::new_with_props(Table, props);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The markup of each `action-row`, in order.
    fn rows_of(h: &str) -> Vec<&str> {
        h.split("data-role=\"action-row\"").skip(1).collect()
    }

    #[test]
    fn e17_the_log_page_lists_newest_first_with_display_time_who_command_target_summary() {
        let tmp = tempfile::tempdir().unwrap();
        let log = ActionLog::open(tmp.path());
        let day = 86_400_000;
        log.record(&act(
            LATE - day,
            Actor::User,
            "add_block",
            "workflow/a",
            "thêm khối",
        ))
        .unwrap();
        log.record(&act(
            LATE,
            Actor::Assistant,
            "assign_all",
            "workflow/b",
            "gán model m",
        ))
        .unwrap();
        let rows = log.read(&Filter::default());
        let days = active_days(&rows, &PLUS7);
        let h = html(rows.clone(), vec![false; 2], days.clone(), None);
        let r = rows_of(&h);
        assert_eq!(r.len(), 2);
        // Newest on top, its time in the display zone (+07:00), not UTC.
        assert!(r[0].contains("14/12/2026 06:30:00"), "{}", r[0]);
        for text in ["Trợ lý", "assign_all", "workflow/b", "gán model m"] {
            assert!(r[0].contains(text), "{text}");
        }
        for text in [
            "13/12/2026 06:30:00",
            "Người dùng",
            "add_block",
            "workflow/a",
            "thêm khối",
        ] {
            assert!(r[1].contains(text), "{text}");
        }
        for head in ["Thời gian", "Ai làm", "Lệnh", "Đối tượng", "Tóm tắt"] {
            assert!(h.contains(&format!(">{head}</th>")), "{head}");
        }
        // Filter by who: the options, and the log keeps only that actor's rows.
        for o in ["Tất cả", "Người dùng", "Trợ lý"] {
            assert!(h.contains(&format!(">{o}</option>")), "{o}");
        }
        let mine = log.read(&Filter {
            by: Some(Actor::User),
            days: None,
        });
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].command, "add_block");
        // Filter by day: one option per day that has a row, in the display's date.
        assert_eq!(days.len(), 2);
        assert!(h.contains(">Mọi ngày</option>"));
        assert!(h.contains(">14/12/2026</option>") && h.contains(">13/12/2026</option>"));
        let on = |d: u64| Filter {
            by: None,
            days: Some(DayRange {
                first_ms: d,
                last_ms: d,
                display: PLUS7,
            }),
        };
        let that_day = log.read(&on(days[0]));
        assert_eq!(that_day.len(), 1);
        assert_eq!(that_day[0].command, "assign_all");
        let h = html(that_day, vec![false], days.clone(), Some(days[0]));
        assert_eq!(rows_of(&h).len(), 1);
        assert!(
            h.contains(&format!("value=\"{}\" selected", days[0])),
            "{h}"
        );
        crate::a11y::assert_controls_named(&h);
    }

    /// The class attribute of the first element whose opening tag carries `marker`.
    fn classes_of<'a>(h: &'a str, marker: &str) -> &'a str {
        let at = h.find(marker).unwrap_or_else(|| panic!("{marker} in {h}"));
        let tag = &h[h[..at].rfind('<').unwrap()..];
        let tag = &tag[..tag.find('>').unwrap()];
        let from = tag.find("class=\"").unwrap() + 7;
        &tag[from..from + tag[from..].find('"').unwrap()]
    }

    #[test]
    fn issue_374_the_log_fits_a_narrow_window_without_breaking_words_or_scrolling_sideways() {
        let rows = vec![act(
            LATE,
            Actor::User,
            "set_block_config",
            "workflow/that",
            "sửa",
        )];
        let h = html(rows, vec![true], vec![LATE], None);
        let row = rows_of(&h)[0];
        // Target and command never break inside a word (only where one would overflow a line).
        for cell in ["set_block_config", "workflow/that"] {
            let classes = classes_of(row, &format!(">{cell}</td>"));
            assert!(!classes.contains("break-all"), "{cell}: {classes}");
        }
        // Below the 1500px breakpoint a row stacks in a wrapping flex box, so no column is squeezed
        // and the undo button stays in view; from 1500px up it is a table row again.
        assert!(classes_of(&h, "data-role=\"action-row\"").contains("flex-wrap"));
        assert!(classes_of(&h, "data-role=\"action-row\"").contains("min-[1500px]:table-row"));
        assert!(h.contains("min-[1500px]:table-row-group"));
    }

    #[test]
    fn e17_an_empty_log_says_there_is_no_action_yet() {
        let h = html(Vec::new(), Vec::new(), Vec::new(), None);
        assert!(h.contains(">Chưa có thao tác nào.</p>"), "{h}");
        assert!(!h.contains("data-role=\"actions-table\""));
    }

    #[test]
    fn e18_only_the_newest_undoable_step_of_its_workflow_can_be_undone_and_undoing_logs_a_line() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("wf-a");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(
            dir.join("workflow.json"),
            r#"{"schema_version":1,"blocks":[]}"#,
        )
        .unwrap();
        let ctx = Context::new();
        let _regs = registry::register_builtins(&ctx).unwrap();
        let _log = actions::provide(&ctx, ActionLog::open(tmp.path()));
        let log = actions::log(&ctx).unwrap();
        let mut slot = Some(Editor::open(&dir, ctx.clone(), PortTypes::default()).unwrap());
        let add = || Command::AddBlock {
            kind: "process".to_owned(),
            position: Position { x: 0.0, y: 0.0 },
        };
        let ed = slot.as_mut().unwrap();
        ed.apply(add()).unwrap();
        ed.apply(add()).unwrap();
        // A step of another workflow, and a failed one of this workflow, are never the one.
        log.record(&act(
            LATE,
            Actor::User,
            "add_block",
            "workflow/wf-b",
            "thêm khối",
        ))
        .unwrap();
        let mut failed = Action::now(Actor::User, "add_block", "workflow/wf-a", "lỗi");
        let rev = slot.as_ref().unwrap().workflow().revision;
        (failed.ok, failed.rev_before, failed.rev_after) = (false, Some(rev), Some(rev));
        log.record(&failed).unwrap();

        let can = |slot: &Option<Editor>| {
            let rows = log.read(&Filter::default());
            let open = slot.as_ref().is_some_and(|ed| has_step(ed, &dir));
            let steps = undoable(&rows, |f| f == "wf-a" && open);
            let can: Vec<bool> = rows.iter().map(|a| steps.contains(&a)).collect();
            (rows, can)
        };
        let (rows, flags) = can(&slot);
        // Newest first: the failed line, wf-b's, then the two adds; only the second add is on.
        assert_eq!(flags, [false, false, true, false]);
        let h = html(rows, flags, Vec::new(), None);
        let r = rows_of(&h);
        let buttons: Vec<_> = r
            .iter()
            .filter(|r| r.contains("Hoàn tác việc này"))
            .collect();
        assert_eq!(buttons.len(), 4, "every row has the button");
        assert!(!r[2].contains(" disabled="), "{}", r[2]);
        for i in [0, 1, 3] {
            assert!(r[i].contains(" disabled="), "{}", r[i]);
            assert!(r[i].contains(&format!("title=\"{}\"", t("actions.undo_only"))));
        }
        assert!(h.contains(t("actions.undo_only")));

        undo_step(&mut slot, &dir, ctx.clone()).unwrap();
        let ed = slot.as_ref().unwrap();
        assert_eq!(ed.workflow().blocks.len(), 1, "the workflow is back");
        let on_disk: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("workflow.json")).unwrap()).unwrap();
        assert_eq!(on_disk["blocks"].as_array().unwrap().len(), 1);
        let (rows, flags) = can(&slot);
        assert_eq!(rows.len(), 5, "one more line");
        assert_eq!(rows[0].command, "undo");
        assert_eq!(rows[0].target, "workflow/wf-a");
        // The undo line is the newest of wf-a and is never undone from here.
        assert_eq!(flags, [false; 5]);
        // A new edit is the newest step again; a canvas edited elsewhere (stale) turns it off.
        slot.as_mut().unwrap().apply(add()).unwrap();
        assert!(can(&slot).1[0]);
        std::fs::write(
            dir.join("workflow.json"),
            r#"{"schema_version":1,"blocks":[]}"#,
        )
        .unwrap();
        assert_eq!(can(&slot).1, [false; 6]);
    }
}
