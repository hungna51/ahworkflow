//! Hot or cold (G19 items 59 to 61): whether the prompt cache of a chat on Claude Code still
//! holds, from the chat's log.

use crate::assistant::session::SessionEvent as E;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heat {
    /// The next message reads the cache; minutes left, rounded up.
    Hot {
        left_min: u64,
    },
    Cold,
    /// Nothing is known: no session yet, or no cache life was reported.
    None,
}

/// `model` is the model the next turn would use (`None` for Claude Code's own default).
pub fn heat(events: &[E], model: Option<&str>, now_ms: u64) -> Heat {
    let found = events.iter().enumerate().rev().find_map(|(i, e)| match e {
        E::ClaudeSession {
            model,
            at_ms,
            ttl_min,
            ..
        } => Some((i, model.as_str(), *at_ms, *ttl_min)),
        _ => None,
    });
    let Some((at, used, at_ms, ttl_min)) = found else {
        return Heat::None;
    };
    if ttl_min == 0 {
        return Heat::None;
    }
    let changed = events[at + 1..]
        .iter()
        .any(|e| matches!(e, E::Summary { .. } | E::Engine { .. }));
    let left = (at_ms + ttl_min * 60_000).saturating_sub(now_ms);
    if changed || used != model.unwrap_or("") || left == 0 {
        return Heat::Cold;
    }
    Heat::Hot {
        left_min: left.div_ceil(60_000),
    }
}
