//! The `ai.limits` service (G4 plan.md §11): at most `max_parallel` calls to one
//! model at a time, shared by the whole app; extra calls queue instead of
//! failing (spec B11). A queued call checks its cancel flag every 100 ms.

use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use crate::context::{Context, Registration};

/// How often a queued call looks at its cancel flag (plan.md §10, §11).
const CANCEL_POLL: Duration = Duration::from_millis(100);

/// Calls in flight per model id.
#[derive(Debug, Default)]
pub struct Limits {
    counts: Mutex<HashMap<String, u32>>,
    freed: Condvar,
}

/// One call's slot; dropping it frees the slot and wakes the queue.
#[must_use = "the slot is freed as soon as the permit is dropped"]
pub struct Permit<'a> {
    limits: &'a Limits,
    model: String,
}

/// Provides one [`Limits`] under `ai.limits`; keep one for the whole app.
pub fn provide(ctx: &Context) -> Registration {
    ctx.provide("ai.limits", Limits::default())
}

impl Limits {
    /// Waits for a free slot on `model` (`max_parallel` 0 counts as 1). Returns
    /// `None` once `cancelled` says so, without taking a slot.
    pub fn acquire(
        &self,
        model: &str,
        max_parallel: u32,
        cancelled: impl Fn() -> bool,
    ) -> Option<Permit<'_>> {
        let max = max_parallel.max(1);
        let mut counts = self.lock();
        loop {
            if cancelled() {
                return None;
            }
            let n = counts.entry(model.to_owned()).or_default();
            if *n < max {
                *n += 1;
                return Some(Permit {
                    limits: self,
                    model: model.to_owned(),
                });
            }
            counts = self
                .freed
                .wait_timeout(counts, CANCEL_POLL)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// A slot on `model` if one is free now; never waits (G12 item 33: a ping takes only a free
    /// place, so it never keeps a job back).
    pub fn try_acquire(&self, model: &str, max_parallel: u32) -> Option<Permit<'_>> {
        let mut counts = self.lock();
        let n = counts.entry(model.to_owned()).or_default();
        if *n >= max_parallel.max(1) {
            return None;
        }
        *n += 1;
        Some(Permit {
            limits: self,
            model: model.to_owned(),
        })
    }

    /// Calls to `model` holding a slot now.
    pub fn in_flight(&self, model: &str) -> u32 {
        self.lock().get(model).copied().unwrap_or(0)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, u32>> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut counts = self.limits.lock();
        if let Some(n) = counts.get_mut(&self.model) {
            *n = n.saturating_sub(1);
        }
        drop(counts);
        // Waiters may be queued on other models too; each re-checks its own.
        self.limits.freed.notify_all();
    }
}
