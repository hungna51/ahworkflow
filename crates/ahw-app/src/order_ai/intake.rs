//! The intake of the app (G19 spec 37 to 41 and 54 to 57): one thread that reads the Teams
//! plugin while the switch is on, and hands the work of the inbox to the order sessions. It
//! runs while the app runs, in the window or in the tray.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{Delivery, Inbox, Job, Notice, NoticeKind};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::status;
use ahw_core::donai::teams::{PluginRun, Teams, ai_name};

use super::hub::OrderAi;
use crate::quy_trinh::chay::{Heard, Rules};
use crate::strings::t;

/// How often Teams is read.
pub const POLL_MS: u64 = 60_000;

/// The Teams plugin installed now: its id and how to run it.
pub type Plugin = (String, Arc<dyn PluginRun>);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Opens a chat of its own for work of no order; an empty error says "later".
pub type OpenChat = Box<dyn Fn(&Delivery) -> Result<(), String> + Send + Sync>;

pub struct Service {
    data_dir: PathBuf,
    hub: Arc<OrderAi>,
    inbox: Inbox,
    polled_ms: Mutex<u64>,
    /// The last failure told at the bell.
    told: Mutex<String>,
    /// The rules of the processes (G20), and who opens a chat for a whole job.
    processes: OnceLock<(Arc<Rules>, OpenChat)>,
    /// When a row the rules need may be read again.
    hear_ms: Mutex<u64>,
}

impl Service {
    pub fn new(data_dir: &Path, hub: Arc<OrderAi>) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            hub,
            inbox: Inbox::new(data_dir),
            polled_ms: Mutex::new(0),
            told: Mutex::default(),
            processes: OnceLock::new(),
            hear_ms: Mutex::default(),
        }
    }

    pub fn set_processes(&self, rules: Arc<Rules>, open: OpenChat) {
        let _ = self.processes.set((rules, open));
    }

    /// A failure is told once, until another one or a success.
    fn tell(&self, why: &str) {
        let mut told = lock(&self.told);
        if *told == why {
            return;
        }
        why.clone_into(&mut told);
        if !why.is_empty() {
            eprintln!("intake: {why}");
        }
    }

    /// Why the last read or delivery failed; empty when it did not.
    pub fn problem(&self) -> Option<Notice> {
        let told = lock(&self.told).clone();
        (!told.is_empty()).then(|| Notice {
            id: String::new(),
            kind: NoticeKind::Problem,
            who: told,
            code: String::new(),
            add: None,
        })
    }

    /// One look: reads Teams when it is time, then delivers what is due. `post` sends a
    /// message to the coordinator chat.
    pub fn tick(
        &self,
        now_ms: u64,
        plugin: Option<Plugin>,
        post: &mut dyn FnMut(&str) -> Result<(), String>,
    ) {
        let mut failed = None;
        let mut polled = false;
        if plugin.is_none() && Settings::load(&self.data_dir).auto {
            failed = Some(t("donai.no_plugin").to_owned());
        }
        if let Some((id, run)) = &plugin {
            let due = {
                let mut at = lock(&self.polled_ms);
                let due = now_ms.saturating_sub(*at) >= POLL_MS;
                if due {
                    *at = now_ms;
                }
                due
            };
            if due {
                match self.inbox.poll(&**run, id, now_ms) {
                    Ok(()) => self.tell(""),
                    Err(e) => failed = Some(e),
                }
                self.note_replies(id, run, now_ms);
                polled = true;
            }
        }
        let work = match self.inbox.due(now_ms) {
            Ok(work) => work,
            Err(e) => return self.tell(&e),
        };
        // New messages only come with a read; the work goes first.
        let hearts = if polled { work.clone() } else { Vec::new() };
        for d in work {
            // An empty error says the work waits for a later look.
            if let Err(e) = self.hand(d, plugin.as_ref(), now_ms, post)
                && !e.is_empty()
            {
                failed = Some(e);
            }
        }
        if let Some(e) = failed {
            self.tell(&e);
        }
        if let Some((id, run)) = &plugin {
            self.put_hearts(&hearts, id, run);
        }
    }

    /// A heart on each message the AI took, once (G32 items 1 to 7). One that fails is let go.
    fn put_hearts(&self, work: &[Delivery], plugin_id: &str, run: &Arc<dyn PluginRun>) {
        for d in work {
            let Some(order) = d.to_heart().filter(|o| o.plugin == plugin_id) else {
                continue;
            };
            let put = match self.inbox.heart_once(&d.id) {
                Ok(true) => Teams::new(Arc::clone(run), order.clone()).heart(&d.id),
                Ok(false) => Ok(()),
                Err(e) => Err(e),
            };
            if let Err(e) = put {
                eprintln!("intake: heart: {e}");
            }
        }
    }

    /// A reply nobody tagged ends the wait too (item 65): the threads of the orders that wait
    /// for one are read. Nothing is written to Teams.
    fn note_replies(&self, plugin_id: &str, run: &Arc<dyn PluginRun>, now_ms: u64) {
        if !Settings::load(&self.data_dir).keep_warm {
            return;
        }
        let mut waiting = status::waiting_checks(&self.data_dir).unwrap_or_default();
        waiting.retain(|(order, ..)| order.plugin == plugin_id);
        if waiting.is_empty() {
            return;
        }
        // What cannot be read now is read at the next look; the chat stays warm meanwhile.
        let Ok(ai) = ai_name(&**run) else { return };
        for (order, check, sent_ms) in waiting {
            let teams = Teams::new(Arc::clone(run), order.clone());
            if teams.replied_since(&ai, &check, sent_ms) == Ok(true)
                && let Err(e) = self.inbox.replied(&order, now_ms.max(sent_ms + 1))
            {
                eprintln!("intake: {e}");
            }
        }
    }

    fn hand(
        &self,
        d: Delivery,
        plugin: Option<&Plugin>,
        now_ms: u64,
        post: &mut dyn FnMut(&str) -> Result<(), String>,
    ) -> Result<(), String> {
        match (d.job, d.order.clone()) {
            (Job::Coordinator, _) => {
                post(&d.text)?;
                self.inbox.done(&d.id)
            }
            (Job::Stop, Some(order)) => {
                self.hub.stop_order(&order.key())?;
                self.inbox.done(&d.id)
            }
            (Job::Start | Job::Message, Some(order)) => {
                let key = order.key();
                if self.hub.holds(&key, &d.id) {
                    return Ok(());
                }
                // Without the plugin it waits in the inbox.
                let Some((_, run)) = plugin.filter(|(id, _)| *id == order.plugin) else {
                    return Ok(());
                };
                if let Some((rules, _)) = self.processes.get() {
                    if now_ms < *lock(&self.hear_ms) {
                        return Err(String::new());
                    }
                    let teams = Teams::new(Arc::clone(run), order.clone());
                    let heard = rules.hear(&d, &|| teams.facts(), now_ms);
                    if heard.is_err() {
                        *lock(&self.hear_ms) = now_ms + POLL_MS;
                    }
                    if heard? == Heard::Taken {
                        return Ok(());
                    }
                }
                // Told at the bell, and tried again at the next look.
                self.hub.ready()?;
                let session = self.hub.session(order, &d.code, Arc::clone(run));
                self.hub.deliver(&session, d);
                Ok(())
            }
            (Job::Start, None) if self.processes.get().is_some() => {
                if let Some((_, open)) = self.processes.get() {
                    open(&d)?;
                }
                self.inbox.done(&d.id)
            }
            // Work that names no order has nowhere to go.
            _ => self.inbox.done(&d.id),
        }
    }

    /// The orders whose chats are to be kept warm now (item 65).
    pub fn warm_orders(&self) -> std::collections::BTreeSet<String> {
        if !Settings::load(&self.data_dir).keep_warm {
            return Default::default();
        }
        let mut keys = status::waiting_reply(&self.data_dir).unwrap_or_default();
        keys.retain(|k| self.hub.board_state(k) != Some(State::Stopped));
        keys
    }
}
