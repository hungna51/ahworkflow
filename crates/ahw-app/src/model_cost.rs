//! The "Model & Chi phí" tab of a workflow (G4 T15, spec C14 to C18): a card per model in
//! use with its blocks, "Gán tất cả khối AI", the real cost from `runs/*/events.jsonl` and the
//! labelled estimate. Every change of a block's model goes through `Editor::assign_model` and
//! `assign_all` of the command layer, so each is one undo step.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ahw_core::ai::cost::{Cost, cost_report, estimate};
use ahw_core::ai::models::{ModelDef, Models};
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::host::Host;
use ahw_core::model::Workflow;
use dioxus::prelude::*;
use serde_json::Value;

use crate::canvas::draw::with_editor;
use crate::run::{PaneHost, controls};
use crate::strings::t;
use ahw_core::format::{Display, day_start};

const DAY: u64 = 86_400_000;

/// How far back the real cost looks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Range {
    Today,
    Week,
    Month,
    #[default]
    All,
}

impl Range {
    const ALL: [Range; 4] = [Range::Today, Range::Week, Range::Month, Range::All];

    /// "Today" starts at midnight of the display time zone.
    fn since(self, now: u64, display: &Display) -> u64 {
        match self {
            Range::Today => day_start(now, display),
            Range::Week => now.saturating_sub(7 * DAY),
            Range::Month => now.saturating_sub(30 * DAY),
            Range::All => 0,
        }
    }

    fn label(self) -> &'static str {
        t(match self {
            Range::Today => "cost.range_today",
            Range::Week => "cost.range_week",
            Range::Month => "cost.range_month",
            Range::All => "cost.range_all",
        })
    }
}

/// An `ai` block as a card lists it.
#[derive(Clone, PartialEq, Debug)]
pub struct BlockRow {
    pub id: String,
    pub title: String,
}

/// The blocks on one model; `model` is `None` for blocks with no (or a removed) model.
#[derive(Clone, PartialEq, Debug)]
pub struct ModelGroup {
    pub model: Option<ModelDef>,
    pub blocks: Vec<BlockRow>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CostRow {
    pub name: String,
    pub cost: Cost,
}

#[derive(Clone, PartialEq, Debug)]
pub struct EstimateRow {
    pub block: String,
    pub title: String,
    pub model: String,
    pub tokens_in: u64,
    pub tokens_out: u64,
    /// Finished jobs averaged; 0 means the typed-in numbers.
    pub jobs: usize,
    pub usd_month: f64,
}

/// Everything the tab shows.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct CostView {
    pub groups: Vec<ModelGroup>,
    /// `(id, name)` of every model that can be chosen.
    pub choices: Vec<(String, String)>,
    /// The model a clicked block, or "Gán tất cả khối AI", moves to.
    pub target: String,
    pub range: Range,
    pub by_model: Vec<CostRow>,
    pub by_block: Vec<CostRow>,
    pub total: Cost,
    /// What keeping caches warm cost in the range (G12 item 38).
    pub keepwarm_usd: f64,
    pub jobs_per_month: u64,
    pub estimate: Vec<EstimateRow>,
    pub estimate_total: f64,
    pub can_undo: bool,
    pub error: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Target(String),
    /// Moves the block to the target model.
    Assign(String),
    AssignAll,
    Undo,
    Range(Range),
    Jobs(u64),
    /// Typed tokens in and out per job of a block with no history.
    Tokens(String, u64, u64),
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The state behind the tab; the component only draws `view`.
pub struct CostController {
    dir: PathBuf,
    models: Models,
    ctx: Context,
    /// Opened on the first change, so its history serves Undo.
    editor: Option<Editor>,
    /// The host of the workflow tab, whose status says whether the workflow can be edited.
    host: Option<Arc<Host>>,
    target: String,
    range: Range,
    display: Display,
    jobs_per_month: u64,
    overrides: BTreeMap<String, (u64, u64)>,
    error: Option<String>,
    pub view: CostView,
}

impl CostController {
    pub fn new(dir: PathBuf, models: Models, ctx: Context) -> Self {
        let mut c = Self {
            dir,
            models,
            ctx,
            editor: None,
            host: None,
            target: String::new(),
            range: Range::default(),
            display: crate::display::UTC,
            jobs_per_month: 100,
            overrides: BTreeMap::new(),
            error: None,
            view: CostView::default(),
        };
        c.refresh();
        c
    }

    /// Sets the time zone "today" is counted in and reads the log again if it changed.
    pub fn set_display(&mut self, display: Display) {
        if self.display != display {
            self.display = display;
            self.refresh();
        }
    }

    pub fn with_host(mut self, host: Arc<Host>) -> Self {
        self.host = Some(host);
        self
    }

    pub fn act(&mut self, action: Action) {
        match action {
            Action::Target(id) => self.target = id,
            Action::Assign(block) => {
                let target = self.target.clone();
                self.edit(|ed| ed.assign_model(&block, &target));
            }
            Action::AssignAll => {
                let target = self.target.clone();
                self.edit(|ed| ed.assign_all(&target).map(drop));
            }
            Action::Undo => self.edit(|ed| ed.undo().map(drop)),
            Action::Range(r) => self.range = r,
            Action::Jobs(n) => self.jobs_per_month = n,
            Action::Tokens(block, tokens_in, tokens_out) => {
                self.overrides.insert(block, (tokens_in, tokens_out));
            }
        }
        self.refresh();
    }

    fn edit(&mut self, f: impl FnOnce(&mut Editor) -> Result<(), ahw_core::command::CommandError>) {
        let editable = (self.host.as_ref()).is_none_or(|h| controls(&h.status()).edit);
        let done = with_editor(&mut self.editor, &self.dir, self.ctx.clone(), editable, f);
        self.error = done.err();
    }

    fn refresh(&mut self) {
        let mut view = CostView {
            range: self.range,
            jobs_per_month: self.jobs_per_month,
            can_undo: self.editor.as_ref().is_some_and(|e| e.history().can_undo()),
            ..CostView::default()
        };
        let read = self.build(&mut view);
        view.error = self
            .error
            .clone()
            .or(read.err().map(|e| format!("{}: {e}", t("cost.read_error"))));
        self.view = view;
    }

    fn build(&mut self, view: &mut CostView) -> Result<(), String> {
        let wf = Workflow::load(&self.dir).map_err(|e| e.to_string())?;
        let list = self.models.list().map_err(|e| e.to_string())?;
        let ai: Vec<_> = wf.blocks.iter().filter(|b| b.kind == "ai").collect();
        let title = |id: &str, own: &str| {
            if own.is_empty() {
                id.to_owned()
            } else {
                own.to_owned()
            }
        };
        let model_of = |b: &ahw_core::model::Block| {
            b.config
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        let row = |b: &&ahw_core::model::Block| BlockRow {
            id: b.id.clone(),
            title: title(&b.id, &b.title),
        };
        for m in &list {
            let blocks: Vec<_> = ai.iter().filter(|b| model_of(b) == m.id).map(row).collect();
            if !blocks.is_empty() {
                let model = Some(m.clone());
                view.groups.push(ModelGroup { model, blocks });
            }
        }
        let unset: Vec<_> = (ai.iter())
            .filter(|b| !list.iter().any(|m| m.id == model_of(b)))
            .map(row)
            .collect();
        if !unset.is_empty() {
            let model = None;
            view.groups.push(ModelGroup {
                model,
                blocks: unset,
            });
        }

        if !list.iter().any(|m| m.id == self.target) {
            let used = view.groups.iter().find_map(|g| g.model.as_ref());
            self.target = used
                .or(list.first())
                .map_or_else(String::new, |m| m.id.clone());
        }
        view.target = self.target.clone();
        view.choices = list
            .iter()
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();

        let model_name = |id: &str| {
            list.iter()
                .find(|m| m.id == id)
                .map_or_else(|| id.to_owned(), |m| m.name.clone())
        };
        let block_title = |id: &str| {
            let own = wf
                .blocks
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.title.as_str());
            title(id, own.unwrap_or_default())
        };
        let report = cost_report(&self.dir, self.range.since(now_ms(), &self.display))
            .map_err(|e| e.to_string())?;
        let rows = |map: &BTreeMap<String, Cost>, name: &dyn Fn(&str) -> String| {
            let mut rows: Vec<_> = (map.iter())
                .map(|(id, cost)| CostRow {
                    name: name(id),
                    cost: *cost,
                })
                .collect();
            rows.sort_by(|a, b| b.cost.usd.total_cmp(&a.cost.usd));
            rows
        };
        view.by_model = rows(&report.by_model, &model_name);
        view.by_block = rows(&report.by_block, &block_title);
        view.total = report.total;
        view.keepwarm_usd = report.keepwarm.usd;

        let est = estimate(
            &self.dir,
            &self.models,
            self.jobs_per_month,
            &self.overrides,
        )
        .map_err(|e| e.to_string())?;
        view.estimate_total = est.total;
        view.estimate = (est.blocks.iter())
            .map(|b| EstimateRow {
                block: b.block.clone(),
                title: block_title(&b.block),
                model: if b.model.is_empty() {
                    t("cost.no_model").to_owned()
                } else {
                    model_name(&b.model)
                },
                tokens_in: b.tokens_in.round() as u64,
                tokens_out: b.tokens_out.round() as u64,
                jobs: b.jobs,
                usd_month: b.usd_month,
            })
            .collect();
        Ok(())
    }
}

fn usd(x: f64) -> String {
    format!("${x:.4}")
}

fn number(e: &FormEvent) -> u64 {
    e.value().trim().parse().unwrap_or(0)
}

const BUTTON: &str = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:opacity-50";
const INPUT: &str = "rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1";
const INPUT_JOBS: &str = "w-24 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1";
const INPUT_TOKENS: &str = "w-28 rounded border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1";
const TH_ROW: &str = "py-1 pr-3 text-left font-normal text-[var(--text)]";
const SECTION: &str = "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3";
const TH: &str = "py-1 pr-3 text-left font-semibold text-[var(--text-muted)]";
const TD: &str = "py-1 pr-3 tabular-nums";
const TD_NOWRAP: &str = "whitespace-nowrap py-1 pr-3 tabular-nums";
const RANGE: &str = "whitespace-nowrap rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]";

/// The tab of the workflow in `dir`.
#[component]
pub fn ModelCost(dir: PathBuf) -> Element {
    let ctx = try_use_context::<Context>().unwrap_or_default();
    let host = try_use_context::<PaneHost>();
    let mut c = use_signal(|| {
        let models = Models::open(crate::data_dir().join("models.json"));
        let c = CostController::new(dir, models, ctx);
        match host {
            Some(host) => c.with_host(host.0),
            None => c,
        }
    });
    let zone = crate::display::use_display();
    if c.peek().display != zone {
        c.write().set_display(zone);
    }
    let view = c.read().view.clone();
    rsx! { CostTab { view, on_action: move |a| c.write().act(a) } }
}

/// Draws `view`; `on_action` reports what the user did.
#[component]
pub fn CostTab(view: CostView, on_action: EventHandler<Action>) -> Element {
    let target_name = (view.choices.iter())
        .find(|(id, _)| *id == view.target)
        .map(|(_, n)| n.clone())
        .unwrap_or_default();
    let no_target = view.target.is_empty();
    let has_blocks = !view.groups.is_empty();
    rsx! {
        div { class: "flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-4 text-sm", "data-role": "model-cost",
            section { class: SECTION, "aria-labelledby": "cost-models-title",
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    h2 { id: "cost-models-title", class: "text-sm font-semibold", {t("cost.models")} }
                    div { class: "flex flex-wrap items-center gap-2",
                        label { class: "flex items-center gap-2", r#for: "cost-target",
                            span { class: "text-xs text-[var(--text-muted)]", {t("cost.target")} }
                            select {
                                id: "cost-target",
                                class: INPUT,
                                "data-role": "cost-target",
                                disabled: no_target,
                                onchange: move |e| on_action.call(Action::Target(e.value())),
                                for (id, name) in view.choices.iter() {
                                    option { key: "{id}", value: "{id}", selected: *id == view.target, {name.as_str()} }
                                }
                            }
                        }
                        button {
                            class: BUTTON,
                            r#type: "button",
                            disabled: no_target || !has_blocks,
                            "data-role": "assign-all",
                            onclick: move |_| on_action.call(Action::AssignAll),
                            {t("cost.assign_all")}
                        }
                        button {
                            class: BUTTON,
                            r#type: "button",
                            disabled: !view.can_undo,
                            "data-role": "cost-undo",
                            onclick: move |_| on_action.call(Action::Undo),
                            {t("cost.undo")}
                        }
                    }
                }
                if let Some(msg) = view.error.clone() {
                    p { class: "mt-2 text-xs text-[var(--err)]", role: "alert", "data-role": "cost-error", {msg} }
                }
                if view.choices.is_empty() {
                    p { class: "mt-2 text-[var(--text-muted)]", "data-role": "cost-no-models", {t("cost.no_models")} }
                }
                if !has_blocks {
                    p { class: "mt-2 text-[var(--text-muted)]", "data-role": "cost-no-ai", {t("cost.no_ai")} }
                }
                ul { class: "mt-3 grid gap-3 sm:grid-cols-2", "aria-label": t("cost.models"),
                    for g in view.groups.iter().cloned() {
                        GroupCard {
                            key: "{g.model.as_ref().map_or(\"\", |m| m.id.as_str())}",
                            on_assign: move |id| on_action.call(Action::Assign(id)),
                            target: view.target.clone(),
                            target_name: target_name.clone(),
                            group: g,
                        }
                    }
                }
            }
            section { class: SECTION, "aria-labelledby": "cost-real-title", "data-role": "cost-real",
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    h2 { id: "cost-real-title", class: "text-sm font-semibold", {t("cost.real")} }
                    div { class: "flex flex-wrap gap-1", role: "group", "aria-label": t("cost.range"),
                        for r in Range::ALL {
                            button {
                                key: "{r.label()}",
                                class: RANGE,
                                r#type: "button",
                                "aria-pressed": (view.range == r).to_string(),
                                "data-role": "cost-range",
                                onclick: move |_| on_action.call(Action::Range(r)),
                                {r.label()}
                            }
                        }
                    }
                }
                if view.by_block.is_empty() {
                    p { class: "mt-2 text-[var(--text-muted)]", "data-role": "cost-empty", {t("cost.empty")} }
                } else {
                    CostTable { title: t("cost.by_model"), first: t("cost.col_model"), rows: view.by_model.clone(), total: view.total }
                    CostTable { title: t("cost.by_block"), first: t("cost.col_block"), rows: view.by_block.clone(), total: view.total }
                }
                if view.keepwarm_usd > 0.0 {
                    p { class: "mt-2 text-xs", "data-role": "cost-keepwarm",
                        span { class: "font-semibold", {t("cost.keepwarm")} }
                        " {usd(view.keepwarm_usd)}"
                    }
                }
            }
            section { class: SECTION, "aria-labelledby": "cost-estimate-title", "data-role": "cost-estimate",
                div { class: "flex flex-wrap items-center justify-between gap-2",
                    h2 { id: "cost-estimate-title", class: "flex items-center gap-2 text-sm font-semibold",
                        {t("cost.estimate")}
                        Tag {}
                    }
                    label { class: "flex items-center gap-2", r#for: "cost-jobs",
                        span { class: "text-xs text-[var(--text-muted)]", {t("cost.jobs_per_month")} }
                        input {
                            id: "cost-jobs",
                            class: INPUT_JOBS,
                            r#type: "number",
                            min: "0",
                            value: "{view.jobs_per_month}",
                            "data-role": "cost-jobs",
                            onchange: move |e| on_action.call(Action::Jobs(number(&e))),
                        }
                    }
                }
                p { class: "mt-1 text-xs text-[var(--text-muted)]", {t("cost.estimate_note")} }
                if !view.estimate.is_empty() {
                    div { class: "mt-2 overflow-x-auto",
                        table { class: "w-full min-w-[32rem] text-xs",
                            thead {
                                tr {
                                    th { scope: "col", class: TH, {t("cost.col_block")} }
                                    th { scope: "col", class: TH, {t("cost.col_model")} }
                                    th { scope: "col", class: TH, {t("cost.in_per_job")} }
                                    th { scope: "col", class: TH, {t("cost.out_per_job")} }
                                    th { scope: "col", class: TH, {t("cost.col_source")} }
                                    th { scope: "col", class: TH, {t("cost.col_month")} }
                                }
                            }
                            tbody {
                                for r in view.estimate.iter().cloned() {
                                    EstimateLine { key: "{r.block}", row: r, on_action }
                                }
                            }
                            tfoot {
                                tr { "data-role": "estimate-total",
                                    th { scope: "row", class: TH, colspan: "5", {t("cost.total")} }
                                    td { class: TD_NOWRAP,
                                        {usd(view.estimate_total)}
                                        " "
                                        Tag {}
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

/// The label that marks a number as an estimate (spec C17).
#[component]
fn Tag() -> Element {
    rsx! {
        span { class: "rounded border border-[var(--border-c)] px-1.5 py-0.5 text-xs font-normal text-[var(--text-muted)]",
            "data-role": "estimate-tag", {t("cost.estimated")} }
    }
}

#[component]
fn GroupCard(
    group: ModelGroup,
    target: String,
    target_name: String,
    on_assign: EventHandler<String>,
) -> Element {
    let (name, id) = match &group.model {
        Some(m) => (m.name.clone(), m.id.clone()),
        None => (t("cost.no_model").to_owned(), String::new()),
    };
    let here = !id.is_empty() && id == target;
    rsx! {
        li { class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface-2)] p-3", "data-role": "cost-model", "data-id": "{id}",
            div { class: "flex flex-wrap items-center justify-between gap-2",
                span { class: "font-semibold", "data-role": "cost-model-name", {name} }
                span { class: "text-xs text-[var(--text-muted)]", "data-role": "cost-count",
                    {format!("{} {}", group.blocks.len(), t("cost.blocks"))} }
            }
            if let Some(m) = group.model.as_ref() {
                p { class: "mt-1 font-mono text-xs text-[var(--text-muted)]", {format!("{} · {}", kind_name(m), m.model_id)} }
                p { class: "text-xs text-[var(--text-muted)]",
                    {format!("${} / ${} {}", m.price_in, m.price_out, t("cost.price"))} }
            }
            ul { class: "mt-2 flex flex-wrap gap-2",
                for b in group.blocks.iter() {
                    li { key: "{b.id}",
                        button {
                            class: BUTTON,
                            r#type: "button",
                            disabled: here || target.is_empty(),
                            title: "{b.id}",
                            "aria-label": t("cost.assign_block").replace("{block}", &b.title).replace("{model}", &target_name),
                            "data-role": "cost-block",
                            "data-block": "{b.id}",
                            onclick: {
                                let id = b.id.clone();
                                move |_| on_assign.call(id.clone())
                            },
                            {b.title.as_str()}
                        }
                    }
                }
            }
        }
    }
}

fn kind_name(m: &ModelDef) -> String {
    serde_json::to_value(m.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A table of real cost with the workflow's total.
#[component]
fn CostTable(title: &'static str, first: &'static str, rows: Vec<CostRow>, total: Cost) -> Element {
    rsx! {
        div { class: "mt-3 overflow-x-auto", "data-role": "cost-table",
            table { class: "w-full min-w-[32rem] text-xs",
                caption { class: "pb-1 text-left text-xs font-semibold", {title} }
                thead {
                    tr {
                        th { scope: "col", class: TH, {first} }
                        th { scope: "col", class: TH, {t("cost.col_in")} }
                        th { scope: "col", class: TH, {t("cost.col_out")} }
                        th { scope: "col", class: TH, {t("cost.col_cache_read")} }
                        th { scope: "col", class: TH, {t("cost.col_cache_write")} }
                        th { scope: "col", class: TH, {t("cost.col_usd")} }
                    }
                }
                tbody {
                    for r in rows.iter() {
                        tr { key: "{r.name}", "data-role": "cost-row",
                            th { scope: "row", class: TH_ROW, {r.name.as_str()} }
                            td { class: TD, {r.cost.tokens_in.to_string()} }
                            td { class: TD, {r.cost.tokens_out.to_string()} }
                            td { class: TD, {r.cost.cache_read.to_string()} }
                            td { class: TD, {r.cost.cache_write.to_string()} }
                            td { class: TD, {usd(r.cost.usd)} }
                        }
                    }
                }
                tfoot {
                    tr { "data-role": "cost-total",
                        th { scope: "row", class: TH, {t("cost.total")} }
                        td { class: TD, {total.tokens_in.to_string()} }
                        td { class: TD, {total.tokens_out.to_string()} }
                        td { class: TD, {total.cache_read.to_string()} }
                        td { class: TD, {total.cache_write.to_string()} }
                        td { class: TD, {usd(total.usd)} }
                    }
                }
            }
        }
    }
}

/// One block of the estimate: tokens from history, or boxes to type them where there is none.
#[component]
fn EstimateLine(row: EstimateRow, on_action: EventHandler<Action>) -> Element {
    let typed = row.jobs == 0;
    let (b_in, b_out) = (row.block.clone(), row.block.clone());
    let (cur_in, cur_out) = (row.tokens_in, row.tokens_out);
    let label = |key: &'static str| format!("{} {}", t(key), row.title);
    rsx! {
        tr { "data-role": "estimate-row", "data-block": "{row.block}",
            th { scope: "row", class: TH_ROW, {row.title.as_str()} }
            td { class: "py-1 pr-3", {row.model.as_str()} }
            if typed {
                td { class: "py-1 pr-3",
                    input {
                        class: INPUT_TOKENS,
                        r#type: "number",
                        min: "0",
                        value: "{row.tokens_in}",
                        "aria-label": label("cost.in_per_job"),
                        "data-role": "override-in",
                        onchange: move |e| on_action.call(Action::Tokens(b_in.clone(), number(&e), cur_out)),
                    }
                }
                td { class: "py-1 pr-3",
                    input {
                        class: INPUT_TOKENS,
                        r#type: "number",
                        min: "0",
                        value: "{row.tokens_out}",
                        "aria-label": label("cost.out_per_job"),
                        "data-role": "override-out",
                        onchange: move |e| on_action.call(Action::Tokens(b_out.clone(), cur_in, number(&e))),
                    }
                }
                td { class: "py-1 pr-3 text-[var(--text-muted)]", {t("cost.source_typed")} }
            } else {
                td { class: TD, {row.tokens_in.to_string()} }
                td { class: TD, {row.tokens_out.to_string()} }
                td { class: "py-1 pr-3 text-[var(--text-muted)]",
                    {t("cost.source_history").replace("{n}", &row.jobs.to_string())} }
            }
            td { class: TD_NOWRAP, {usd(row.usd_month)} " " Tag {} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::ai::models::{ModelEdit, blank};
    use ahw_core::events::{self, Event, EventKind};
    use serde_json::json;
    use std::fs;
    use std::path::Path;

    /// `m1` costs 2 in / 10 out per million tokens, `m2` 1 in / 5 out.
    struct Fixture {
        _root: tempfile::TempDir,
        wf: PathBuf,
        c: CostController,
    }

    fn write_events(wf: &Path, job: &str, block: &str, age_ms: u64, tokens: (u64, u64)) {
        let at = now_ms() - age_ms;
        let call = EventKind::AiCall {
            model: "m1".to_owned(),
            tokens_in: tokens.0,
            tokens_out: tokens.1,
            price_in: 2.0,
            price_out: 10.0,
            duration_ms: 5,
        };
        for (time_ms, kind) in [(at, call), (at + 1, EventKind::AiFinal { steps: 1 })] {
            let event = Event {
                time_ms,
                job: job.to_owned(),
                block: block.to_owned(),
                kind,
            };
            events::append(wf, &event).unwrap();
        }
    }

    /// Blocks: `a` (not AI), `b` and `c` on m1, `d` on m2, `e` with no model.
    /// History: block `b` ran j1 (1000 in, 500 out, now) and j2 (3000, 1500, 3 days ago).
    fn fixture() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let wf = root.path().join("wf");
        fs::create_dir_all(&wf).unwrap();
        let ai = |id: &str, model: Value| json!({ "id": id, "kind": "ai", "config": { "model": model } });
        let doc = json!({ "schema_version": 1, "blocks": [
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
            ai("b", json!("m1")), ai("c", json!("m1")), ai("d", json!("m2")), ai("e", Value::Null),
        ], "wires": [] });
        fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
        let models = Models::open(root.path().join("models.json"));
        for (index, (id, name, price)) in [
            ("m1", "Model Một", (2.0, 10.0)),
            ("m2", "Model Hai", (1.0, 5.0)),
        ]
        .into_iter()
        .enumerate()
        {
            let mut def = blank();
            (def.id, def.name, def.model_id) = (id.to_owned(), name.to_owned(), format!("{id}-x"));
            (def.price_in, def.price_out) = price;
            def.endpoint = "http://127.0.0.1:1/v1".to_owned();
            models.apply(ModelEdit::Insert { index, def }).unwrap();
        }
        write_events(&wf, "j1", "b", 1000, (1000, 500));
        write_events(&wf, "j2", "b", 3 * DAY, (3000, 1500));
        let c = CostController::new(wf.clone(), models, Context::new());
        Fixture { _root: root, wf, c }
    }

    /// E-29: "today" starts at midnight of the display time zone.
    #[test]
    fn e29_today_follows_the_display_time_zone() {
        use ahw_core::format::DateFormat;
        let at = |offset_min| Display {
            offset_min,
            date: DateFormat::Dmy,
        };
        // 2026-12-14 02:00 UTC; an event the evening before, 2026-12-13 18:00 UTC.
        let now = 1_797_213_600_000;
        let evening = 1_797_184_800_000;
        assert!(
            evening >= Range::Today.since(now, &at(420)),
            "today at +07:00"
        );
        assert!(
            evening < Range::Today.since(now, &at(0)),
            "yesterday at UTC"
        );
        // The other ranges are not moved by the time zone.
        assert_eq!(
            Range::Week.since(now, &at(420)),
            Range::Week.since(now, &at(0))
        );
        assert_eq!(Range::All.since(now, &at(420)), 0);
    }

    fn model_of(wf: &Path, block: &str) -> Value {
        let doc: Value =
            serde_json::from_slice(&fs::read(wf.join("workflow.json")).unwrap()).unwrap();
        let b = doc["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["id"] == block)
            .unwrap();
        b["config"]["model"].clone()
    }

    fn counts(c: &CostController) -> Vec<(String, Vec<String>)> {
        (c.view.groups.iter())
            .map(|g| {
                let name = g.model.as_ref().map_or(String::new(), |m| m.id.clone());
                (name, g.blocks.iter().map(|b| b.id.clone()).collect())
            })
            .collect()
    }

    #[component]
    fn Show(view: CostView) -> Element {
        rsx! { CostTab { view, on_action: |_| {} } }
    }

    fn html(c: &CostController) -> String {
        let mut dom = VirtualDom::new_with_props(
            Show,
            ShowProps {
                view: c.view.clone(),
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// The part of `html` of one element that starts at `needle`, up to the next one like it.
    fn piece<'a>(html: &'a str, needle: &str) -> &'a str {
        let from = html.find(needle).unwrap_or_else(|| panic!("no {needle}"));
        let rest = &html[from + needle.len()..];
        &html[from..from + needle.len() + rest.find(needle).unwrap_or(rest.len())]
    }

    #[test]
    fn a23_01_a_card_per_model_in_use_shows_the_right_block_count() {
        let f = fixture();
        assert_eq!(
            counts(&f.c),
            [
                ("m1".to_owned(), vec!["b".to_owned(), "c".to_owned()]),
                ("m2".to_owned(), vec!["d".to_owned()]),
                (String::new(), vec!["e".to_owned()]),
            ]
        );
        let page = html(&f.c);
        let m1 = piece(&page, "data-role=\"cost-model\" data-id=\"m1\"");
        assert!(
            m1.contains("Model Một") && m1.contains("2 module") && m1.contains("m1-x"),
            "{m1}"
        );
        assert!(m1.contains("$2 / $10"), "{m1}");
        let none = piece(&page, "data-role=\"cost-model\" data-id=\"\"");
        assert!(
            none.contains("Chưa chọn model") && none.contains("1 module"),
            "{none}"
        );
        // Not an AI block, and a model with no block, get no card.
        assert!(!page.contains("data-block=\"a\""));
    }

    #[test]
    fn a23_02_pressing_a_block_moves_it_to_the_chosen_model_and_the_card_follows() {
        let mut f = fixture();
        f.c.act(Action::Target("m2".to_owned()));
        f.c.act(Action::Assign("b".to_owned()));
        assert_eq!(model_of(&f.wf, "b"), json!("m2"));
        assert_eq!(model_of(&f.wf, "c"), json!("m1"));
        assert_eq!(counts(&f.c)[0], ("m1".to_owned(), vec!["c".to_owned()]));
        assert_eq!(counts(&f.c)[1].1, ["b", "d"]);
        assert!(piece(&html(&f.c), "data-role=\"cost-model\" data-id=\"m2\"").contains("2 module"));
        // Each block button names the block and the model it goes to.
        let page = html(&f.c);
        assert!(
            page.contains("aria-label=\"Chuyển c sang Model Hai\""),
            "{page}"
        );
        // The block already on the chosen model has nothing to do.
        let b = piece(&page, "data-role=\"cost-block\" data-block=\"b\"");
        assert!(b.contains("disabled"), "{b}");
    }

    #[test]
    fn a23_03_assign_all_sets_every_ai_block_and_one_undo_gives_it_back() {
        let mut f = fixture();
        assert!(!f.c.view.can_undo);
        f.c.act(Action::Target("m2".to_owned()));
        f.c.act(Action::AssignAll);
        for id in ["b", "c", "d", "e"] {
            assert_eq!(model_of(&f.wf, id), json!("m2"), "{id}");
        }
        assert_eq!(
            counts(&f.c),
            [(
                "m2".to_owned(),
                ["b", "c", "d", "e"].map(String::from).to_vec()
            )]
        );
        assert!(f.c.view.can_undo);
        f.c.act(Action::Undo);
        assert_eq!(model_of(&f.wf, "b"), json!("m1"));
        assert_eq!(model_of(&f.wf, "d"), json!("m2"));
        assert_eq!(model_of(&f.wf, "e"), Value::Null);
        assert_eq!(counts(&f.c).len(), 3);
        assert!(!f.c.view.can_undo, "assign all was one step");
    }

    #[test]
    fn a23_04_a_change_that_cannot_be_made_says_why_and_changes_nothing() {
        let mut f = fixture();
        f.c.act(Action::Assign("a".to_owned()));
        assert!(f.c.view.error.is_some());
        assert_eq!(counts(&f.c).len(), 3);
        assert!(html(&f.c).contains("data-role=\"cost-error\""));
        f.c.act(Action::Target("m2".to_owned()));
        f.c.act(Action::Assign("b".to_owned()));
        assert!(f.c.view.error.is_none());
    }

    #[test]
    fn a23_05_the_real_cost_uses_logged_tokens_and_prices_in_each_range() {
        let mut f = fixture();
        // All: j1 0.0070 + j2 0.0210, in the 4 decimals the tab shows.
        let v = &f.c.view;
        assert_eq!((v.total.tokens_in, v.total.tokens_out), (4000, 2000));
        let page = html(&f.c);
        let total = piece(&page, "data-role=\"cost-total\"");
        assert!(
            total.contains("4000") && total.contains("2000") && total.contains("$0.0280"),
            "{total}"
        );
        let by_model = piece(&page, "data-role=\"cost-table\"");
        assert!(
            by_model.contains("Model Một") && by_model.contains("$0.0280"),
            "{by_model}"
        );
        let rows =
            f.c.view
                .by_block
                .iter()
                .map(|r| r.name.as_str())
                .collect::<Vec<_>>();
        assert_eq!(rows, ["b"]);
        // Today keeps only j1; 7 days keeps both; the 30 days of this log keep both too.
        f.c.act(Action::Range(Range::Today));
        assert_eq!(f.c.view.total.tokens_in, 1000);
        assert!(html(&f.c).contains("$0.0070"));
        f.c.act(Action::Range(Range::Week));
        assert_eq!(f.c.view.total.tokens_in, 4000);
        f.c.act(Action::Range(Range::Month));
        assert_eq!(f.c.view.total.tokens_in, 4000);
        assert!(html(&f.c).contains("aria-pressed=\"true\""));
        // A range with no run says so instead of drawing empty tables.
        fs::remove_dir_all(f.wf.join("runs")).unwrap();
        f.c.act(Action::Range(Range::All));
        let page = html(&f.c);
        assert!(
            page.contains("data-role=\"cost-empty\"") && !page.contains("data-role=\"cost-table\"")
        );
    }

    #[test]
    fn a23_06_the_estimate_is_labelled_and_boxes_are_only_for_blocks_with_no_history() {
        let mut f = fixture();
        f.c.act(Action::Jobs(100));
        // b averages 2000 in / 1000 out of 2 jobs on m1: 100 * (2000*2 + 1000*10) / 1e6 = 1.4.
        let b = f.c.view.estimate.iter().find(|r| r.block == "b").unwrap();
        assert_eq!((b.tokens_in, b.tokens_out, b.jobs), (2000, 1000, 2));
        assert!((b.usd_month - 1.4).abs() < 1e-9);
        // c has no history: typed tokens (1e6 in, 1e5 out) on m1 give 100 * 3e6 / 1e6 = 300.
        f.c.act(Action::Tokens("c".to_owned(), 1_000_000, 100_000));
        let c = f.c.view.estimate.iter().find(|r| r.block == "c").unwrap();
        assert_eq!((c.tokens_in, c.tokens_out, c.jobs), (1_000_000, 100_000, 0));
        assert!((c.usd_month - 300.0).abs() < 1e-9);
        assert!((f.c.view.estimate_total - 301.4).abs() < 1e-9);

        let page = html(&f.c);
        let est = &page[page.find("data-role=\"cost-estimate\"").unwrap()..];
        assert!(
            est.contains("Chi phí ước tính") && est.contains("data-role=\"estimate-tag\""),
            "{est}"
        );
        assert!(est.contains("$301.4000"), "{est}");
        assert!(est.contains("2 job gần nhất"), "{est}");
        // Typing boxes: b has history so none; c, d and e have none, two boxes each.
        let line = |id: &str| {
            let from = est
                .find(&format!("data-role=\"estimate-row\" data-block=\"{id}\""))
                .unwrap();
            let rest = &est[from + 1..];
            &est[from..from + 1 + rest.find("<tr").unwrap()]
        };
        assert!(!line("b").contains("override-in"));
        for id in ["c", "d", "e"] {
            let l = line(id);
            assert!(
                l.contains("override-in") && l.contains("override-out") && l.contains("nhập tay"),
                "{l}"
            );
        }
        assert!(line("c").contains("value=\"1000000\""));
        assert!(line("e").contains("Chưa chọn model"));
        // The jobs per month box is there with its value.
        let jobs = piece(est, "data-role=\"cost-jobs\"");
        assert!(jobs.contains("100"), "{jobs}");
    }

    #[test]
    fn a23_07_the_view_follows_a_model_removed_from_the_list_and_an_empty_workflow() {
        let mut f = fixture();
        // A block on a model that is gone counts as "chưa chọn model", so Assign all can fix it.
        let models = Models::open(f._root.path().join("models.json"));
        models
            .apply(ModelEdit::Remove {
                id: "m2".to_owned(),
            })
            .unwrap();
        f.c.act(Action::Range(Range::All));
        assert_eq!(
            counts(&f.c)[1],
            (String::new(), vec!["d".to_owned(), "e".to_owned()])
        );
        assert_eq!(f.c.view.target, "m1");

        let empty = tempfile::tempdir().unwrap();
        fs::write(
            empty.path().join("workflow.json"),
            r#"{"schema_version":1,"blocks":[],"wires":[]}"#,
        )
        .unwrap();
        let c = CostController::new(
            empty.path().to_owned(),
            Models::open(empty.path().join("none.json")),
            Context::new(),
        );
        let page = html(&c);
        assert!(
            page.contains("data-role=\"cost-no-ai\"")
                && page.contains("data-role=\"cost-no-models\"")
        );
        assert!(page.contains("disabled"));
    }
}

#[cfg(test)]
mod g12_tests {
    use super::*;
    use ahw_core::ai::models::{ModelEdit, Models};
    use ahw_core::events::{Event, EventKind};
    use serde_json::json;
    use std::fs;

    /// KH-36: the cost tab shows the cache tokens read and written. The total 0.01305 USD is
    /// shown to four places, as every sum of the tab always was.
    #[test]
    fn kh36_the_cost_table_has_the_cache_columns() {
        let cost = Cost {
            tokens_in: 2600,
            tokens_out: 40,
            cache_read: 500,
            cache_write: 2000,
            usd: 0.01305,
        };
        let rows = vec![CostRow {
            name: "m1".to_owned(),
            cost,
        }];
        #[component]
        fn Frame(rows: Vec<CostRow>, total: Cost) -> Element {
            rsx! { CostTable { title: "t", first: "f", rows, total } }
        }
        let mut dom = VirtualDom::new_with_props(Frame, FrameProps { rows, total: cost });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        for text in ["Đọc đệm", "Ghi đệm", ">500<", ">2000<", "$0.0131"] {
            assert!(h.contains(text), "{text} in {h}");
        }
    }

    /// KH-60: the pings of a warm-keeping are a line of their own in the cost tab.
    #[test]
    fn kh60_the_cost_tab_has_a_line_for_keeping_warm() {
        let root = tempfile::tempdir().unwrap();
        let wf = root.path().join("wf");
        fs::create_dir_all(&wf).unwrap();
        let doc = json!({ "schema_version": 1, "blocks": [
            { "id": "ai1", "kind": "ai", "config": { "model": "m1" } }], "wires": [] });
        fs::write(wf.join("workflow.json"), doc.to_string()).unwrap();
        let models = Models::open(root.path().join("models.json"));
        let mut def = ahw_core::ai::models::blank();
        (def.id, def.name, def.model_id) = ("m1".into(), "M1".into(), "m1-x".into());
        models.apply(ModelEdit::Insert { index: 0, def }).unwrap();
        let at = now_ms();
        let call = EventKind::AiCall {
            model: "m1".into(),
            tokens_in: 100,
            tokens_out: 10,
            price_in: 2.0,
            price_out: 10.0,
            duration_ms: 1,
        };
        let event = Event {
            time_ms: at,
            job: "j1".into(),
            block: "ai1".into(),
            kind: call,
        };
        ahw_core::events::append(&wf, &event).unwrap();
        let dir = wf.join("state/conversations/ai1");
        fs::create_dir_all(&dir).unwrap();
        let ping = json!({ "ts": at, "module": "ai1", "key": "D-1", "usd": 0.03, "result": "hit" });
        fs::write(
            dir.join("keepwarm.jsonl"),
            format!(
                "{ping}
{ping}
{ping}
"
            ),
        )
        .unwrap();
        let c = CostController::new(wf, models, Context::new());
        assert!(
            (c.view.keepwarm_usd - 0.09).abs() < 1e-9,
            "{}",
            c.view.keepwarm_usd
        );
        let mut dom = VirtualDom::new_with_props(
            Frame,
            FrameProps {
                view: c.view.clone(),
            },
        );
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(
            h.contains("data-role=\"cost-keepwarm\"")
                && h.contains("Giữ ấm")
                && h.contains("$0.0900"),
            "{h}"
        );
    }

    #[component]
    fn Frame(view: CostView) -> Element {
        rsx! { CostTab { view, on_action: |_| {} } }
    }
}
