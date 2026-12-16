//! The area of a plugin's `[[tab]]` (G5b P7): runs the tab's command, then draws the table, list or
//! text it printed, with the buttons it offered. Also the left-bar items for the plugins that are on.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5b-plan.md` D6.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::plugin_tab::{self, Action, TabBody, TabError, TabView};
use ahw_core::plugins::{PluginManager, Status};
use dioxus::prelude::*;

use crate::plugins_page::Rev;
use crate::shell::PluginNav;
use crate::strings::t;

/// One left-bar item per `[[tab]]` of every plugin that is on, in plugin order.
pub fn nav_items(manager: &PluginManager) -> Vec<PluginNav> {
    let mut items = Vec::new();
    for row in manager.list() {
        if row.status != Status::Enabled {
            continue;
        }
        let Some(info) = manager.info(&row.id) else {
            continue;
        };
        for tab in info.tabs {
            items.push(PluginNav {
                plugin: row.id.clone(),
                tab: tab.name,
                title: tab.title,
            });
        }
    }
    items
}

/// The plugin folder and command of one tab, when that plugin is on and declares it.
pub fn target(manager: &PluginManager, plugin: &str, tab: &str) -> Option<(PathBuf, Vec<String>)> {
    let on = manager
        .list()
        .iter()
        .any(|r| r.id == plugin && r.status == Status::Enabled);
    let decl = manager
        .info(plugin)
        .filter(|_| on)?
        .tabs
        .into_iter()
        .find(|d| d.name == tab)?;
    Some((manager.plugin_dir(plugin), decl.command))
}

/// What the area shows.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    Loading,
    Ready(TabView),
    Failed(String),
}

type Runner = dyn Fn(&Path, &[String]) -> Result<TabView, TabError>;

/// Runs `command` through `run` and turns the outcome into a [`State`].
fn exec(run: &Runner, dir: &Path, command: &[String]) -> State {
    match run(dir, command) {
        Ok(v) => State::Ready(v),
        Err(e) => State::Failed(e.to_string()),
    }
}

/// Runs a tab command for real, with the time limit of the plan.
pub fn run_real(dir: &Path, command: &[String]) -> State {
    exec(
        &|d, c| plugin_tab::run_tab(d, c, plugin_tab::TIMEOUT),
        dir,
        command,
    )
}

/// One tab's area: which command it runs now (the tab's own at first, then a button's) and what it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    dir: PathBuf,
    now: Vec<String>,
    pub state: State,
}

impl Panel {
    pub fn new(dir: PathBuf, own: Vec<String>) -> Self {
        Self {
            dir,
            now: own,
            state: State::Loading,
        }
    }

    /// The folder and command the next run uses.
    pub fn job(&self) -> (PathBuf, Vec<String>) {
        (self.dir.clone(), self.now.clone())
    }

    /// "Thử lại": runs the same command again.
    pub fn retry(&mut self) {
        self.state = State::Loading;
    }

    /// A button: its command replaces the view when it finishes.
    pub fn act(&mut self, index: usize) -> bool {
        let State::Ready(v) = &self.state else {
            return false;
        };
        let Some(Action { command, .. }) = v.actions.get(index) else {
            return false;
        };
        self.now = command.clone();
        self.state = State::Loading;
        true
    }
}

/// The area of tab `tab` of plugin `plugin`. Give it a `key` of both so another tab starts afresh.
#[component]
pub fn PluginTab(plugin: String, tab: String) -> Element {
    let manager = try_use_context::<Arc<PluginManager>>();
    let rev = try_use_context::<Rev>();
    // Another page switched or removed plugins: draw again.
    let _ = rev.map(|r| (r.0)());
    let found = manager.as_ref().and_then(|m| target(m, &plugin, &tab));
    let title = manager
        .as_ref()
        .and_then(|m| m.info(&plugin))
        .and_then(|i| i.tabs.into_iter().find(|d| d.name == tab))
        .map_or_else(|| tab.clone(), |d| d.title);
    match found {
        Some((dir, command)) => rsx! { Loaded { key: "{plugin}/{tab}", title, dir, command } },
        None => rsx! {
            TabArea { title, state: State::Failed(t("plugintab.gone").to_owned()), on_retry: |()| {}, on_action: |_| {} }
        },
    }
}

/// A tab whose plugin is on: runs its command and keeps the state.
#[component]
fn Loaded(title: String, dir: PathBuf, command: Vec<String>) -> Element {
    let mut panel = use_signal(|| Panel::new(dir, command));
    let mut run = use_signal(|| 0u32);
    // Every `run` bump runs the panel's current command off the UI thread.
    let _load = use_resource(move || async move {
        let at = run();
        let (dir, command) = panel.peek().job();
        let done = tokio::task::spawn_blocking(move || run_real(&dir, &command))
            .await
            .unwrap_or_else(|e| State::Failed(e.to_string()));
        // A newer run has begun: this one is stale.
        if *run.peek() == at {
            panel.write().state = done;
        }
    });
    let state = panel.read().state.clone();
    rsx! {
        TabArea {
            title,
            state,
            on_retry: move |()| {
                panel.write().retry();
                *run.write() += 1;
            },
            on_action: move |i: usize| {
                if panel.write().act(i) {
                    *run.write() += 1;
                }
            },
        }
    }
}

const BTN: &str = "rounded border border-[var(--border-c)] px-3 py-1.5 hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";

/// The area, drawn from a state.
#[component]
pub fn TabArea(
    title: String,
    state: State,
    on_retry: EventHandler<()>,
    on_action: EventHandler<usize>,
) -> Element {
    rsx! {
        section {
            class: "flex min-h-0 min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-4",
            "aria-label": title.clone(),
            "data-role": "plugin-tab",
            h2 { class: "truncate text-base font-semibold", {title.as_str()} }
            match state {
                State::Loading => rsx! {
                    p { class: "text-[var(--text-muted)]", role: "status", "data-role": "plugin-tab-loading",
                        {t("plugintab.loading")}
                    }
                },
                State::Failed(message) => rsx! {
                    div {
                        class: "flex flex-col items-start gap-2 rounded-lg border border-[var(--err)] bg-[var(--surface)] p-3",
                        role: "alert",
                        "data-role": "plugin-tab-error",
                        p { class: "break-words", {t("plugintab.error")} " " {message} }
                        button {
                            class: BTN,
                            r#type: "button",
                            "data-role": "plugin-tab-retry",
                            onclick: move |_| on_retry.call(()),
                            {t("plugintab.retry")}
                        }
                    }
                },
                State::Ready(view) => rsx! { Body { view, on_action } },
            }
        }
    }
}

#[component]
fn Body(view: TabView, on_action: EventHandler<usize>) -> Element {
    rsx! {
        match &view.body {
            TabBody::Table { columns, rows } => rsx! {
                // The card scrolls sideways, so a wide table never widens the page.
                div {
                    class: "max-w-full overflow-x-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                    "data-role": "plugin-tab-scroll",
                    tabindex: "0",
                    table { class: "w-full border-collapse text-left text-sm", "data-role": "plugin-tab-table",
                        thead {
                            tr {
                                for c in columns.iter() {
                                    th { class: "whitespace-nowrap border-b border-[var(--border-c)] px-3 py-2 font-semibold", scope: "col", {c.as_str()} }
                                }
                            }
                        }
                        tbody {
                            for row in rows.iter() {
                                tr {
                                    for cell in row.iter() {
                                        td { class: "border-b border-[var(--border-c)] px-3 py-2", {cell.as_str()} }
                                    }
                                }
                            }
                        }
                    }
                }
                if rows.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                }
            },
            TabBody::List(items) => rsx! {
                ul { class: "flex flex-col gap-1", "data-role": "plugin-tab-list",
                    for item in items.iter() {
                        li { class: "rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
                            div { class: "break-words font-medium", {item.title.as_str()} }
                            if !item.subtitle.is_empty() {
                                div { class: "break-words text-xs text-[var(--text-muted)]", {item.subtitle.as_str()} }
                            }
                        }
                    }
                }
                if items.is_empty() {
                    p { class: "text-[var(--text-muted)]", {t("plugintab.empty")} }
                }
            },
            // shortcut: the two G8 views only say their name until task B4 draws them.
            TabBody::Thread(_) => rsx! { p { class: "text-[var(--text-muted)]", "thread" } },
            TabBody::Sections(_) => rsx! { p { class: "text-[var(--text-muted)]", "sections" } },
            TabBody::Text(text) => rsx! {
                pre { class: "whitespace-pre-wrap break-words rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-3 text-sm", "data-role": "plugin-tab-text",
                    {text.as_str()}
                }
            },
        }
        if view.truncated {
            p { class: "text-xs text-[var(--text-muted)]", role: "note", "data-role": "plugin-tab-truncated",
                {t("plugintab.truncated")}
            }
        }
        if !view.actions.is_empty() {
            div {
                class: "flex flex-wrap gap-2",
                role: "group",
                "aria-label": t("plugintab.actions"),
                "data-role": "plugin-tab-actions",
                for (i, a) in view.actions.iter().enumerate() {
                    button {
                        key: "{i}",
                        class: BTN,
                        r#type: "button",
                        "data-role": "plugin-tab-action",
                        onclick: move |_| on_action.call(i),
                        {a.label.as_str()}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::context::Context;
    use ahw_core::plugin_tab::ListItem;

    fn ssr(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn view(body: TabBody, actions: Vec<Action>, truncated: bool) -> TabView {
        TabView {
            body,
            actions,
            truncated,
        }
    }

    fn cmd(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| (*s).to_owned()).collect()
    }

    fn html_of(state: State) -> String {
        #[component]
        fn Root(state: State) -> Element {
            rsx! { TabArea { title: "Đơn hàng", state, on_retry: |()| {}, on_action: |_| {} } }
        }
        let mut dom = VirtualDom::new_with_props(Root, RootProps { state });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn pl23_open_shows_loading_first() {
        let h = html_of(State::Loading);
        assert!(h.contains("data-role=\"plugin-tab-loading\""), "{h}");
        assert!(h.contains("Đang tải"), "{h}");
        assert!(!h.contains("<table"), "{h}");
    }

    #[test]
    fn pl23_a_table_is_drawn_inside_a_scrolling_card() {
        let h = html_of(State::Ready(view(
            TabBody::Table {
                columns: vec!["Mã".into(), "Trạng thái".into()],
                rows: vec![vec!["A1".into(), "Mới".into()]],
            },
            vec![],
            false,
        )));
        assert!(
            h.contains("<th") && h.contains("Mã") && h.contains("Trạng thái"),
            "{h}"
        );
        assert!(
            h.contains("<td") && h.contains("A1") && h.contains("Mới"),
            "{h}"
        );
        // The table sits in a card that scrolls sideways, so 375 px does not widen the page.
        let card = h.find("plugin-tab-scroll").expect("scroll card");
        assert!(h[..card].rfind("overflow-x-auto").is_some(), "{h}");
        assert!(h.find("<table").unwrap() > card, "{h}");
    }

    #[test]
    fn pl23_a_list_and_a_text_are_drawn() {
        let h = html_of(State::Ready(view(
            TabBody::List(vec![
                ListItem {
                    title: "Đơn 1".into(),
                    subtitle: "Mới".into(),
                },
                ListItem {
                    title: "Đơn 2".into(),
                    subtitle: String::new(),
                },
            ]),
            vec![],
            false,
        )));
        assert_eq!(h.matches("<li").count(), 2, "{h}");
        assert!(
            h.contains("Đơn 1") && h.contains("Mới") && h.contains("Đơn 2"),
            "{h}"
        );
        let h = html_of(State::Ready(view(
            TabBody::Text("xin chào\ndòng hai".into()),
            vec![],
            false,
        )));
        assert!(h.contains("<pre") && h.contains("xin chào"), "{h}");
    }

    #[test]
    fn pl23_a_failed_command_shows_a_card_with_retry() {
        let h = html_of(State::Failed("exited with code 3: lỗi".into()));
        assert!(h.contains("role=\"alert\""), "{h}");
        assert!(h.contains("exited with code 3: lỗi"), "{h}");
        let retry = &h[h
            .find("data-role=\"plugin-tab-retry\"")
            .expect("retry button")..];
        assert!(retry.contains("Thử lại"), "{h}");
    }

    #[test]
    fn pl23_actions_are_buttons_with_their_labels_and_a_cut_is_said() {
        let h = html_of(State::Ready(view(
            TabBody::Text("x".into()),
            vec![
                Action {
                    label: "Làm mới".into(),
                    command: cmd(&["p", "--lam-moi"]),
                },
                Action {
                    label: "Xuất".into(),
                    command: cmd(&["p", "--xuat"]),
                },
            ],
            true,
        )));
        assert_eq!(
            h.matches("data-role=\"plugin-tab-action\"").count(),
            2,
            "{h}"
        );
        assert!(h.contains("Làm mới") && h.contains("Xuất"), "{h}");
        assert!(h.contains("plugin-tab-truncated"), "{h}");
    }

    #[test]
    fn pl23_an_action_runs_its_command_and_its_result_replaces_the_view() {
        let first = view(
            TabBody::Text("một".into()),
            vec![Action {
                label: "Làm mới".into(),
                command: cmd(&["p", "--lam-moi"]),
            }],
            false,
        );
        let mut panel = Panel::new(PathBuf::from("dir"), cmd(&["p"]));
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p"]));
        // The tab's own command ran; no action exists yet to press.
        assert!(!panel.act(0));
        panel.state = State::Ready(first);
        assert!(!panel.act(5), "no such button");
        assert!(panel.act(0));
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p", "--lam-moi"]));
        // The fake runner stands in for the process: the new view replaces the old one.
        let run = |_: &Path, c: &[String]| Ok(view(TabBody::Text(c.join(" ")), vec![], false));
        panel.state = exec(&run, &panel.job().0, &panel.job().1);
        assert!(
            matches!(&panel.state, State::Ready(v) if v.body == TabBody::Text("p --lam-moi".into()))
        );
        // Retry after a failure runs the same command again.
        panel.retry();
        assert_eq!(panel.state, State::Loading);
        assert_eq!(panel.job().1, cmd(&["p", "--lam-moi"]));
    }

    #[test]
    fn pl23_a_runner_error_becomes_a_failed_state() {
        let run = |_: &Path, _: &[String]| Err(TabError::Timeout(30.0));
        let s = exec(&run, Path::new("d"), &cmd(&["p"]));
        assert!(matches!(s, State::Failed(m) if m.contains("timed out")));
    }

    #[test]
    fn pl23_a_tab_of_a_missing_plugin_says_so() {
        fn app() -> Element {
            rsx! { PluginTab { plugin: "nope", tab: "x" } }
        }
        let h = ssr(app);
        assert!(h.contains("Tab này không còn"), "{h}");
        assert!(h.contains("plugin-tab-retry"), "{h}");
    }

    /// A plugin folder in a data folder, loaded by a manager.
    fn manager(data: &Path, plugins: &[(&str, &str)]) -> PluginManager {
        for (name, toml) in plugins {
            let dir = data.join("plugins").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("plugin.toml"), toml).unwrap();
        }
        PluginManager::new(Context::new(), data)
    }

    const WITH_TABS: &str = "[[tab]]\nname = \"don\"\ntitle = \"Đơn hàng\"\ncommand = [\"p\"]\n\n[[tab]]\nname = \"kho\"\ntitle = \"Kho\"\ncommand = [\"p\", \"kho\"]\n";

    #[test]
    fn pl22_nav_items_follow_the_plugins_that_are_on() {
        let data = tempfile::tempdir().unwrap();
        let m = manager(
            data.path(),
            &[
                ("b-plugin", WITH_TABS),
                (
                    "a-plugin",
                    "[[tab]]\nname = \"a\"\ntitle = \"Mục A\"\ncommand = [\"p\"]\n",
                ),
                ("none", "[plugin]\ntitle = \"Không tab\"\n"),
            ],
        );
        let items = nav_items(&m);
        let seen: Vec<_> = items
            .iter()
            .map(|n| (n.plugin.as_str(), n.tab.as_str(), n.title.as_str()))
            .collect();
        assert_eq!(
            seen,
            [
                ("a-plugin", "a", "Mục A"),
                ("b-plugin", "don", "Đơn hàng"),
                ("b-plugin", "kho", "Kho"),
            ]
        );
        m.set_enabled("b-plugin", false).unwrap();
        assert_eq!(nav_items(&m).len(), 1);
        assert!(target(&m, "b-plugin", "don").is_none());
        assert_eq!(target(&m, "a-plugin", "a").unwrap().1, cmd(&["p"]));
    }
}
