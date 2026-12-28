//! What the assistant asks of the window (G22): show a diagram, say whether the user is changing
//! it, draw a picture, run a process. Its tools wait on another thread for the answers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ahw_core::assistant::app::{Item, ShellAct, UiAsk};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::chay::TaskNow;
use super::dieu_kien::TryRules;
use super::trang::{Page, Panel};
use super::{Env, Runner, don, mo_ta};
use crate::strings::t;

/// A window that is asleep must not keep a turn waiting.
const WAIT: Duration = Duration::from_secs(20);

type Answer = Result<Value, String>;
/// With the time after which nobody waits for the answer.
type Message = (UiAsk, Instant, Sender<Answer>);

/// The side of the tools.
pub struct Asker(Mutex<Sender<Message>>);

/// The side of the window.
#[derive(Clone)]
pub struct Asked(Arc<Mutex<Receiver<Message>>>);

pub fn pair() -> (Asker, Asked) {
    let (tx, rx) = channel();
    (Asker(Mutex::new(tx)), Asked(Arc::new(Mutex::new(rx))))
}

impl Asker {
    pub fn ask(&self, ask: UiAsk) -> Answer {
        let gone = |_| t("assistant.ui_silent").to_owned();
        let (tx, rx) = channel();
        let sent = (self.0.lock().unwrap_or_else(PoisonError::into_inner)).send((
            ask,
            Instant::now() + WAIT,
            tx,
        ));
        sent.map_err(|_| t("assistant.ui_silent").to_owned())?;
        rx.recv_timeout(WAIT).map_err(gone)?
    }
}

/// The query the assistant wants on the Orders tab, until its table takes it.
#[derive(Clone, Copy)]
pub struct AskedTable(pub Signal<Option<Value>>);

/// What the assistant may bring to the front.
#[derive(Clone, Copy)]
pub struct Shows {
    pub workflow: Callback<()>,
    pub calendar: Callback<()>,
    /// False when no plugin has the Orders tab.
    pub orders: Callback<(), bool>,
    /// The source, id and code of an order, and whether its AI tab comes first.
    pub order: Callback<(String, String, String, bool), Result<(), String>>,
}

/// Answers the tools.
pub fn use_answers(asked: Asked, show: Shows, shell: super::cua_so::Shell) {
    let env = use_context::<Env>();
    let page = use_context::<Page>();
    let desk = use_context::<mo_ta::Desk>();
    let calendar = use_context::<crate::calendar::Desk>();
    let runner = use_context::<Runner>();
    let trial = use_context::<TryRules>();
    let table = use_context::<AskedTable>();
    let files = use_context::<crate::files_dock::FilesOpen>();
    let rev = use_context::<crate::plugins_page::Rev>();
    let models = use_context::<crate::settings::ModelsDraft>().0;
    use_future(move || {
        let (asked, env, shell) = (asked.clone(), env.clone(), shell.clone());
        async move {
            loop {
                // Taken before waiting: the lock must not live across an await.
                let next = (asked.0.lock().unwrap_or_else(PoisonError::into_inner)).try_recv();
                let Ok((ask, until, back)) = next else {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                };
                // The tool said it failed: doing it now would open a session nobody expects.
                if Instant::now() >= until {
                    continue;
                }
                let answer = match ask {
                    UiAsk::Editing(Item::Models) => Ok(json!(*models.peek())),
                    // Settings would close, and what is typed there with it.
                    ask if *models.peek() && leaves_settings(&ask) => {
                        Err(t("assistant.models_editing").into())
                    }
                    UiAsk::Png(svg) => mo_ta::png(&svg).await.map(|b| json!(b)),
                    UiAsk::Table(stdin) => {
                        let shown = show.orders.call(());
                        if shown {
                            { table }.0.set(Some(stdin));
                        }
                        shown
                            .then_some(Value::Null)
                            .ok_or_else(|| t("assistant.no_orders").to_owned())
                    }
                    UiAsk::File(path) => {
                        { files }.0.set(Some(path));
                        Ok(Value::Null)
                    }
                    UiAsk::Editing(Item::Calendar(id)) => Ok(json!(calendar.editing(&id))),
                    UiAsk::Changed(Item::Calendar(_)) => {
                        calendar.refresh();
                        Ok(Value::Null)
                    }
                    UiAsk::Open(Item::Calendar(_)) => {
                        show.calendar.call(());
                        Ok(Value::Null)
                    }
                    UiAsk::Shell(act) => shell.act(act),
                    UiAsk::Refresh => {
                        rev.bump();
                        Ok(Value::Null)
                    }
                    other => answer(other, &env, page, desk, runner, trial, show),
                };
                // The turn may have been stopped meanwhile.
                let _ = back.send(answer);
            }
        }
    });
}

fn leaves_settings(ask: &UiAsk) -> bool {
    match ask {
        UiAsk::Open(_) | UiAsk::Table(_) => true,
        UiAsk::Shell(ShellAct::Page(name)) => {
            !["settings/", "plugin/"].iter().any(|p| name.starts_with(p))
        }
        _ => false,
    }
}

fn answer(
    ask: UiAsk,
    env: &Env,
    page: Page,
    desk: mo_ta::Desk,
    runner: Runner,
    trial: TryRules,
    show: Shows,
) -> Answer {
    let mut shelf = desk.shelf;
    match ask {
        UiAsk::Editing(Item::Doc(id)) => Ok(json!(
            shelf.peek().docs.get(&id).is_some_and(mo_ta::Open::edited)
        )),
        UiAsk::Editing(Item::Process(skill)) => {
            let steps = (page.model.peek().skills.get(&skill)).is_some_and(|o| o.edited());
            Ok(json!(
                steps || page.rules_draft.peek().as_ref() == Some(&skill)
            ))
        }
        UiAsk::Editing(Item::Orders { source, ids }) => Ok(json!(
            ids.iter()
                .any(|id| crate::order_window::is_dirty(&source, id))
        )),
        UiAsk::Order {
            source,
            id,
            code,
            ai,
        } => (show.order.call((source, id, code, ai))).map(|()| Value::Null),
        UiAsk::Changed(Item::Doc(_)) => {
            shelf.write().refresh(&env.data_dir);
            Ok(Value::Null)
        }
        UiAsk::Changed(Item::Process(_)) => {
            page.edit(|m| m.refresh(env));
            Ok(Value::Null)
        }
        UiAsk::Open(item) => {
            // Leaving would lose what is typed there or waits for a yes.
            if page.rules_draft.peek().is_some()
                || matches!(&*page.panel.peek(), Panel::Compare(..) | Panel::NewSkill(_))
            {
                return Err(t("assistant.ui_editing").into());
            }
            show.workflow.call(());
            match item {
                Item::Doc(id) => desk.show_document(id),
                Item::Process(skill) => page.go(Some(skill), None),
                Item::Orders { .. } | Item::Models | Item::Calendar(_) => {}
            }
            Ok(Value::Null)
        }
        UiAsk::Run { skill, order } => {
            let key = match order {
                Some(code) => {
                    let head = format!("{code} · ");
                    let found = (runner.orders.call(()).into_iter())
                        .find(|(_, words)| words.starts_with(&head));
                    let lost = || t("qt.run_lost_order").replace("{code}", &code);
                    Some(found.ok_or_else(lost)?.0)
                }
                None => None,
            };
            runner.run.call((skill, key)).map(Value::String)
        }
        UiAsk::Try(rules) => {
            let found = trial.0.call(rules)?;
            Ok(json!({ "orders_seen": found.seen, "matching": found.codes }))
        }
        UiAsk::Tasks => {
            let now = try_consume_context::<TaskNow>().map(|l| l.0.peek().clone());
            let model = page.model.peek();
            let rows = don::rows(&now.unwrap_or_default(), &model, None);
            Ok(don::told(&rows, &model))
        }
        UiAsk::DropMatch { skill, order } => {
            let now = try_consume_context::<TaskNow>().map(|l| l.0.peek().clone());
            let rows = don::rows(&now.unwrap_or_default(), &page.model.peek(), Some(&skill));
            let id = (rows.iter().filter(|r| r.task.live.name == order))
                .find_map(|r| r.task.fire())
                .ok_or_else(|| t("qt.drop_no_match").to_owned())?;
            let drops = try_consume_context::<super::bo::Drops>();
            let drops = drops.ok_or_else(|| t("assistant.ui_silent").to_owned())?;
            drops.drop_match.call(id.to_owned());
            Ok(json!({ "dropped": order }))
        }
        // Answered before they get here.
        UiAsk::Png(_)
        | UiAsk::Shell(_)
        | UiAsk::Refresh
        | UiAsk::Table(_)
        | UiAsk::File(_)
        | UiAsk::Editing(Item::Models | Item::Calendar(_))
        | UiAsk::Changed(Item::Orders { .. } | Item::Models | Item::Calendar(_))
        | UiAsk::OrdersChanged { .. }
        | UiAsk::OrderAi { .. } => Err(t("assistant.ui_silent").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g22_a_tool_gets_the_answer_of_the_window_and_a_closed_window_is_said() {
        let (asker, asked) = pair();
        let ask = UiAsk::Editing(Item::Doc("a".into()));
        let window = {
            let asked = asked.clone();
            std::thread::spawn(move || {
                let (ask, _, back) = asked.0.lock().unwrap().recv().unwrap();
                back.send(Ok(json!(true))).unwrap();
                ask
            })
        };
        assert_eq!(asker.ask(ask.clone()), Ok(json!(true)));
        assert_eq!(window.join().unwrap(), ask);
        drop(asked);
        assert_eq!(asker.ask(ask), Err(t("assistant.ui_silent").to_owned()));
    }
}
