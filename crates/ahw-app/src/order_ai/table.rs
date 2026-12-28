//! The status table of the coordinator chat (G19 spec 35 and 60): each order, what it waits
//! for, what was sent and whether its chat is hot. A row opens the order's AI tab.

use std::collections::BTreeSet;
use std::path::Path;

use ahw_core::claude::warm::Heat;
use ahw_core::donai::SendKind;
use ahw_core::donai::outbox::Status as Sent;
use ahw_core::donai::status::{self, SendLine, Waiting};
use dioxus::prelude::*;

use crate::assistant::heat_icon;
use crate::strings::t;

/// The sends a row names, the newest last.
const SHOWN: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct TableRow {
    pub key: String,
    pub code: String,
    pub level: String,
    /// What it waits for.
    pub state: String,
    /// It waits for the PO.
    pub wait: bool,
    pub sends: String,
    /// The heat of its chat in words, and whether it is cold.
    pub heat: Option<(String, bool)>,
}

fn sent_words(s: &SendLine) -> String {
    let kind = match s.kind {
        SendKind::Check => t("donai.sent_check"),
        SendKind::Submit => t("donai.sent_submit"),
        SendKind::Question => t("donai.sent_question"),
        SendKind::Unable => t("donai.sent_unable"),
    };
    let how = match s.status {
        Sent::Sent if s.auto => t("donai.sent_auto"),
        Sent::Sent => t("donai.sent_po"),
        Sent::Waiting => t("donai.sent_waiting"),
        Sent::Sending => t("donai.sent_sending"),
        Sent::Failed => t("donai.sent_failed"),
        Sent::Unknown => t("donai.sent_unknown"),
        Sent::Rejected => t("donai.sent_rejected"),
    };
    format!("{kind} ({how})")
}

/// `cards`: the orders with a card of the session that waits.
pub fn table_rows(
    data_dir: &Path,
    now_ms: u64,
    cards: &BTreeSet<String>,
) -> Result<Vec<TableRow>, String> {
    Ok(status::rows(data_dir, now_ms)?
        .into_iter()
        .map(|r| {
            let waiting = if cards.contains(&r.key) {
                Waiting::Question
            } else {
                r.waiting
            };
            let from = r.sends.len().saturating_sub(SHOWN);
            let sends: Vec<String> = r.sends[from..].iter().map(sent_words).collect();
            TableRow {
                code: r.code,
                level: if r.level.is_empty() {
                    "?".into()
                } else {
                    r.level
                },
                state: waiting.words(),
                wait: matches!(
                    waiting,
                    Waiting::Question | Waiting::Approval | Waiting::Check
                ),
                sends: sends.join(", "),
                heat: None,
                key: r.key,
            }
        })
        .collect())
}

const HEAD: &str = "grid grid-cols-[minmax(0,1fr)_52px_minmax(0,1.5fr)] gap-2 py-1.5 text-xs text-[var(--text-muted)]";
const ROW: &str = "grid w-full grid-cols-[minmax(0,1fr)_52px_minmax(0,1.5fr)] gap-2 border-t border-[var(--border-c)] py-1.5 text-left hover:bg-[var(--hover-bg)]";

#[component]
pub fn StatusTable(rows: Vec<TableRow>, on_open: EventHandler<(String, String)>) -> Element {
    rsx! {
        section {
            class: "mx-2.5 mt-2 flex max-h-64 shrink-0 flex-col overflow-y-auto rounded-xl border border-[var(--border-c)] bg-[var(--surface)] px-3 py-1",
            "aria-label": t("donai.table"),
            "data-role": "status-table",
            div { class: HEAD,
                span { {t("donai.col_order")} }
                span { {t("donai.col_level")} }
                span { {t("donai.col_where")} " · " {t("donai.col_sent")} }
            }
            if rows.is_empty() {
                p { class: "border-t border-[var(--border-c)] py-1.5 text-[var(--text-muted)]", {t("donai.no_orders")} }
            }
            for row in rows {
                button {
                    key: "{row.key}",
                    class: ROW,
                    r#type: "button",
                    "data-role": "status-row",
                    "aria-label": t("donai.open_order").replace("{code}", &row.code),
                    onclick: {
                        let open = (row.key.clone(), row.code.clone());
                        move |_| on_open.call(open.clone())
                    },
                    span { class: "break-words font-semibold text-[var(--accent-c)]", {row.code.clone()} }
                    span { {row.level.clone()} }
                    span { class: if row.wait { "break-words text-[var(--warn)]" } else { "break-words" },
                        {row.state.clone()}
                        if !row.sends.is_empty() {
                            span { class: "block text-xs text-[var(--text-muted)]", {row.sends.clone()} }
                        }
                        if let Some((heat, cold)) = row.heat.clone() {
                            span { class: "flex items-center gap-1.5 text-xs text-[var(--text-muted)]", "data-role": "status-heat",
                                // Only hot or cold picks the icon; the minutes are in the words.
                                {heat_icon(if cold { Heat::Cold } else { Heat::Hot { left_min: 0 } })}
                                {heat}
                            }
                        }
                    }
                }
            }
        }
    }
}
