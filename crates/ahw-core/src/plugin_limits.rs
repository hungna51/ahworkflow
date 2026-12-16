//! The `plugin.limits` service (G7 plan K9): the ceiling of a listening plugin, shared by
//! every engine of the app. Each engine reports how many jobs from the plugin's source
//! blocks it has running; a source block lets a job out only while the sum is under the
//! ceiling (spec item 25). An `ahw` in another process has its own (item 27).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use crate::context::{Context, Registration};

/// Jobs running now, per (workflow folder, plugin).
#[derive(Debug, Default)]
pub struct PluginLimits {
    counts: Mutex<HashMap<(PathBuf, String), usize>>,
    /// (plugin, workflow folder) of every listener running now, for the plugin's page.
    listening: Mutex<BTreeSet<(String, PathBuf)>>,
}

/// Provides one [`PluginLimits`] under `plugin.limits`; keep one for the whole app.
pub fn provide(ctx: &Context) -> Registration {
    ctx.provide("plugin.limits", PluginLimits::default())
}

/// The counts, locked: what a source block holds from the moment it counts its running
/// jobs until it has taken the next one, so no other block or engine counts in between.
pub struct Gate<'a>(std::sync::MutexGuard<'a, HashMap<(PathBuf, String), usize>>);

impl PluginLimits {
    /// Locks the counts of every engine.
    pub fn gate(&self) -> Gate<'_> {
        Gate(self.counts.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Records that the engine of `workflow` has `running` jobs of `plugin` now; 0 when it stops.
    pub fn report(&self, workflow: &Path, plugin: &str, running: usize) {
        self.gate().set(workflow, plugin, running);
    }

    /// Records whether the listener of `plugin` runs for the engine of `workflow`.
    pub fn set_listening(&self, workflow: &Path, plugin: &str, on: bool) {
        let mut all = self
            .listening
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let key = (plugin.to_owned(), workflow.to_owned());
        if on {
            all.insert(key);
        } else {
            all.remove(&key);
        }
    }

    /// The workflow folders the listener of `plugin` runs for now, sorted.
    pub fn listening(&self, plugin: &str) -> Vec<PathBuf> {
        let all = self
            .listening
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let ours = all.iter().filter(|(p, _)| p == plugin);
        ours.map(|(_, wf)| wf.clone()).collect()
    }

    /// Jobs of `plugin` running in every engine, as last reported.
    pub fn in_flight(&self, plugin: &str) -> usize {
        self.gate().sum(plugin)
    }
}

impl Gate<'_> {
    /// Records that the engine of `workflow` has `running` jobs of `plugin` now.
    pub fn set(&mut self, workflow: &Path, plugin: &str, running: usize) {
        let key = (workflow.to_owned(), plugin.to_owned());
        if running == 0 {
            self.0.remove(&key);
        } else {
            self.0.insert(key, running);
        }
    }

    fn sum(&self, plugin: &str) -> usize {
        (self.0.iter().filter(|(k, _)| k.1 == plugin))
            .map(|(_, n)| n)
            .sum()
    }

    /// Records that the engine of `workflow` has `running` jobs of `plugin`, then counts one
    /// more for it if the sum over every engine is under `ceiling`. The caller takes that
    /// job before it lets go of the gate.
    pub fn admit(&mut self, workflow: &Path, plugin: &str, running: usize, ceiling: usize) -> bool {
        self.set(workflow, plugin, running);
        let room = self.sum(plugin) < ceiling;
        if room {
            self.set(workflow, plugin, running + 1);
        }
        room
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admit_counts_every_engine_against_the_ceiling() {
        let l = PluginLimits::default();
        let (a, b) = (Path::new("a"), Path::new("b"));
        assert!(l.gate().admit(a, "p", 0, 2));
        assert!(l.gate().admit(b, "p", 0, 2));
        assert!(!l.gate().admit(a, "p", 1, 2), "a has 1, b has 1");
        assert!(
            l.gate().admit(a, "q", 0, 2),
            "another plugin has its own ceiling"
        );
        l.report(b, "p", 0);
        assert!(l.gate().admit(a, "p", 1, 2));
        assert_eq!(l.in_flight("p"), 2);
    }
}
