//! Messages the user sends while the chat works (G25). The turn hands them to Claude Code, which
//! reads them after the running step; until then each can be dropped.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::ai::provider::ImagePart;

/// One message sent in the middle of a turn.
#[derive(Debug, Clone, PartialEq)]
pub struct Late {
    /// The app's own number for it.
    pub key: u64,
    pub text: String,
    pub images: Vec<ImagePart>,
    /// The workflow that was on screen.
    pub workflow: String,
}

struct Item {
    late: Late,
    /// Claude Code has it, but has not read it.
    handed: bool,
    dropped: bool,
}

#[derive(Default)]
struct State {
    /// A turn that takes messages runs now.
    open: bool,
    items: Vec<Item>,
    /// Handed over and dropped since: Claude Code is to be told.
    take_back: Vec<u64>,
}

/// The messages of one chat between being sent and being read.
#[derive(Default)]
pub struct Inbox(Mutex<State>);

impl Inbox {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes a message for the turn that runs now; `false` when none takes it.
    pub fn put(&self, late: Late) -> bool {
        let mut s = self.lock();
        if s.open {
            s.items.push(Item {
                late,
                handed: false,
                dropped: false,
            });
        }
        s.open
    }

    /// What is not read yet, in order.
    pub fn unread(&self) -> Vec<(u64, String)> {
        (self.lock().items.iter())
            .filter(|i| !i.dropped)
            .map(|i| (i.late.key, i.late.text.clone()))
            .collect()
    }

    /// Takes an unread message back.
    pub fn drop_unread(&self, key: u64) -> bool {
        let mut s = self.lock();
        let Some(at) = (s.items.iter()).position(|i| i.late.key == key && !i.dropped) else {
            return false;
        };
        if s.items[at].handed {
            // Claude Code may read it in this moment: then it is logged as read after all.
            s.items[at].dropped = true;
            s.take_back.push(key);
        } else {
            s.items.remove(at);
        }
        true
    }

    /// The messages the last turn ended without reading, once.
    pub fn take_left(&self) -> Vec<Late> {
        let mut s = self.lock();
        if s.open {
            return Vec::new();
        }
        (s.items.drain(..))
            .filter(|i| !i.dropped)
            .map(|i| i.late)
            .collect()
    }

    pub(super) fn open(&self) {
        self.lock().open = true;
    }

    /// The turn takes no more messages. Unless `anyway`, only when none waits.
    pub(super) fn close(&self, anyway: bool) -> bool {
        let mut s = self.lock();
        if !anyway && s.items.iter().any(|i| !i.dropped) {
            return false;
        }
        s.open = false;
        s.take_back.clear();
        true
    }

    /// What to hand over now, and what to take back.
    pub(super) fn next(&self) -> (Vec<Late>, Vec<u64>) {
        let mut s = self.lock();
        let new = (s.items.iter_mut())
            .filter(|i| !i.handed)
            .map(|i| {
                i.handed = true;
                i.late.clone()
            })
            .collect();
        (new, std::mem::take(&mut s.take_back))
    }

    /// Claude Code says it reads message `key` now, or that it took it back (`read` false).
    pub(super) fn gone(&self, key: u64, read: bool) -> Option<Late> {
        let mut s = self.lock();
        let at = (s.items.iter()).position(|i| i.handed && i.late.key == key)?;
        let item = s.items.remove(at);
        read.then_some(item.late)
    }
}
