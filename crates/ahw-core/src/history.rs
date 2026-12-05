//! In-memory undo and redo for one open workflow. A step is the edits one
//! command made, or every move of one drag; undoing it applies the inverses
//! as a new revision. Closing the workflow drops the history.

use crate::change::{Change, Edit};

#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub(crate) forward: Vec<Edit>,
    /// Already in the order to apply: last edit's inverse first.
    pub(crate) inverse: Vec<Edit>,
    drag: Option<u64>,
}

#[derive(Debug, Default)]
pub struct History {
    undo: Vec<Step>,
    redo: Vec<Step>,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Records a new edit and clears redo. Changes with the same `drag` as
    /// the step on top join that step.
    pub(crate) fn record(&mut self, changes: Vec<Change>, drag: Option<u64>) {
        self.redo.clear();
        let (forward, mut inverse): (Vec<_>, Vec<_>) =
            changes.into_iter().map(|c| (c.forward, c.inverse)).unzip();
        inverse.reverse();
        match self.undo.last_mut() {
            Some(top) if drag.is_some() && top.drag == drag => {
                top.forward.extend(forward);
                inverse.append(&mut top.inverse);
                top.inverse = inverse;
            }
            _ => self.undo.push(Step {
                forward,
                inverse,
                drag,
            }),
        }
    }

    pub(crate) fn peek_undo(&self) -> Option<&Step> {
        self.undo.last()
    }

    pub(crate) fn peek_redo(&self) -> Option<&Step> {
        self.redo.last()
    }

    /// Call only after the top undo step was applied.
    pub(crate) fn undone(&mut self) {
        let mut step = self.undo.pop().expect("an undo step was applied");
        step.drag = None;
        self.redo.push(step);
    }

    /// Call only after the top redo step was applied.
    pub(crate) fn redone(&mut self) {
        let step = self.redo.pop().expect("a redo step was applied");
        self.undo.push(step);
    }
}
