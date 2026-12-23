//! The confirmation card (plan.md H5). A tool at level `Ask` makes the agent wait here: the
//! interface shows [`Confirmer::pending`] cards and answers with [`Confirmer::decide`]; no
//! answer in [`TIMEOUT`] counts as a refusal.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a card waits for the user.
pub const TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// How long a permission card of an order session waits: nobody may be watching.
pub const ORDER_WORK_WAIT: Duration = Duration::from_secs(3 * 60);
const POLL: Duration = Duration::from_millis(100);

/// What the card shows: the exact work about to run.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// The id of the model's tool call.
    pub id: String,
    pub tool: String,
    pub summary: String,
    /// The arguments the tool will run with, as they are.
    pub args: Value,
    /// The card has a password box for the user (`set_key`); the model never sees the value.
    pub wants_secret: bool,
}

/// The user's answer. `secret` is what they typed in the password box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow {
        secret: Option<String>,
    },
    Deny,
    /// The answers of a question card, one list per question.
    Answer(Vec<Vec<String>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Allowed { secret: Option<String> },
    Denied,
    Answered(Vec<Vec<String>>),
    TimedOut,
    Cancelled,
}

#[derive(Default)]
struct State {
    cards: Vec<Card>,
    answers: Vec<(String, Decision)>,
}

/// No `Debug`: a decision may hold a key.
pub struct Confirmer {
    state: Mutex<State>,
    changed: Condvar,
    timeout: Duration,
}

impl Default for Confirmer {
    fn default() -> Self {
        Self::with_timeout(TIMEOUT)
    }
}

impl Confirmer {
    pub fn with_timeout(timeout: Duration) -> Self {
        Self {
            state: Mutex::default(),
            changed: Condvar::new(),
            timeout,
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The cards waiting for an answer, oldest first.
    pub fn pending(&self) -> Vec<Card> {
        self.lock().cards.clone()
    }

    /// Answers card `id`; `false` when there is no such card (already answered or gone).
    pub fn decide(&self, id: &str, decision: Decision) -> bool {
        let mut state = self.lock();
        if !state.cards.iter().any(|c| c.id == id) {
            return false;
        }
        state.answers.push((id.to_owned(), decision));
        self.changed.notify_all();
        true
    }

    /// Shows `card` and waits for the answer, the timeout, or `cancel`.
    pub fn ask(&self, card: Card, cancel: &AtomicBool) -> Outcome {
        self.ask_within(card, cancel, self.timeout)
    }

    /// [`Self::ask`] waiting at most `limit`, when that is shorter than the timeout.
    pub fn ask_within(&self, card: Card, cancel: &AtomicBool, limit: Duration) -> Outcome {
        let id = card.id.clone();
        let until = Instant::now() + limit.min(self.timeout);
        let mut state = self.lock();
        state.cards.push(card);
        let outcome = loop {
            if let Some(at) = state.answers.iter().position(|(i, _)| *i == id) {
                break match state.answers.remove(at).1 {
                    Decision::Allow { secret } => Outcome::Allowed { secret },
                    Decision::Deny => Outcome::Denied,
                    Decision::Answer(answers) => Outcome::Answered(answers),
                };
            }
            if cancel.load(Ordering::SeqCst) {
                break Outcome::Cancelled;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break Outcome::TimedOut;
            }
            state = self
                .changed
                .wait_timeout(state, left.min(POLL))
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        };
        state.cards.retain(|c| c.id != id);
        outcome
    }
}
