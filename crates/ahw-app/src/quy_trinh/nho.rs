//! What the assistant asks of the window (G22): show a diagram, say whether the user is changing
//! it, draw a picture, run a process. Its tools wait on another thread for the answers.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ahw_core::assistant::app::{Item, UiAsk};
use dioxus::prelude::*;
use serde_json::{Value, json};

use super::dieu_kien::TryRules;
use super::trang::{Page, Panel};
use super::{Env, Runner, mo_ta};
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

/// Answers the tools; `show` brings the Workflow tab to the front.
pub fn use_answers(asked: Asked, show: Callback<()>) {
    let env = use_context::<Env>();
    let page = use_context::<Page>();
    let desk = use_context::<mo_ta::Desk>();
    let runner = use_context::<Runner>();
    let trial = use_context::<TryRules>();
    use_future(move || {
        let (asked, env) = (asked.clone(), env.clone());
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
                    UiAsk::Png(svg) => mo_ta::png(&svg).await.map(|b| json!(b)),
                    other => answer(other, &env, page, desk, runner, trial, show),
                };
                // The turn may have been stopped meanwhile.
                let _ = back.send(answer);
            }
        }
    });
}

fn answer(
    ask: UiAsk,
    env: &Env,
    page: Page,
    desk: mo_ta::Desk,
    runner: Runner,
    trial: TryRules,
    show: Callback<()>,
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
            show.call(());
            match item {
                Item::Doc(id) => desk.show_document(id),
                Item::Process(skill) => page.go(Some(skill), None),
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
        UiAsk::Png(_) => Err(t("qt.export_failed").into()),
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
