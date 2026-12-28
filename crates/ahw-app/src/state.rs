//! Engine events to UI state: a reducer, and a bridge that batches every
//! event that arrived during one frame into a single UI update.

use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use ahw_core::context::{Context, Registration};
use ahw_core::engine::BlockState;
use ahw_core::events::{Event, EventKind};
use ahw_core::snapshot::{BlockStatus, LOG_LINES};
use dioxus::prelude::*;
use tokio::sync::mpsc;

/// One UI update at most per frame (60 Hz).
pub const FRAME: Duration = Duration::from_millis(16);

/// Which page the workspace shows (G2b).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Workflow,
    /// The work calendar (G28), there without any plugin.
    Calendar,
    /// A plugin's `[[tab]]` (G5b P7); which one is kept by the app, so this stays `Copy`.
    Plugin,
}

/// Whether the Settings modal is open after a key press: `Ctrl + ,` toggles it, Esc closes it.
/// `busy` (a drag or an open inner modal/dialog) leaves it as it is. `key` is the DOM
/// `KeyboardEvent.key`.
pub fn settings_on_key(open: bool, key: &str, ctrl: bool, busy: bool) -> bool {
    if busy {
        return open;
    }
    match key {
        "," if ctrl => !open,
        "Escape" => false,
        _ => open,
    }
}

/// Counts the Esc presses of the whole app (see `KEYS_JS` in `main.rs`), so a panel that is not
/// on a focused element can still close on Esc.
#[derive(Clone, Copy)]
pub struct EscapePress(pub Signal<u64>);

impl EscapePress {
    pub fn press(mut self) {
        *self.0.write() += 1;
    }
}

/// Shuts `open` at every Esc press. Does nothing where the app gave no [`EscapePress`].
pub fn close_on_escape(mut open: Signal<bool>) {
    let esc = try_use_context::<EscapePress>();
    use_effect(move || {
        if esc.is_some_and(|e| (e.0)() > 0) {
            open.set(false);
        }
    });
}

/// Counts Esc presses intended for an open confirmation card in Settings, so Esc still closes
/// the card when focus moved outside it.
#[derive(Clone, Copy)]
pub struct ModalEscape(pub Signal<u64>);

impl ModalEscape {
    pub fn press(mut self) {
        *self.0.write() += 1;
    }
}

/// Tracks how many confirmation cards are currently mounted, so app-level Esc does not leave
/// Settings while one is open.
#[derive(Clone, Default)]
pub struct OpenModals(std::sync::Arc<std::sync::atomic::AtomicUsize>);

/// Decrements [`OpenModals`] when the mounted confirmation card unmounts.
pub struct ModalGuard(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Clone for ModalGuard {
    fn clone(&self) -> Self {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self(self.0.clone())
    }
}

impl Drop for ModalGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

impl OpenModals {
    pub fn enter(&self) -> ModalGuard {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        ModalGuard(self.0.clone())
    }

    pub fn is_open(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed) > 0
    }
}

/// What the UI shows of the running workflow, kept current by [`UiState::apply`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UiState {
    pub blocks: Vec<BlockStatus>,
    /// Events seen per block since the app started, by block id.
    pub logs: HashMap<String, BlockLog>,
}

/// The newest [`LOG_LINES`] events of one block, and how many came in all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BlockLog {
    pub total: u64,
    pub lines: VecDeque<Event>,
}

impl UiState {
    /// Folds one engine event in. A block not seen before is added at the end.
    pub fn apply(&mut self, ev: &Event) {
        // Not about a block; the workflow view reloads on its own.
        if let EventKind::WorkflowChanged { .. } = ev.kind {
            return;
        }
        let log = self.logs.entry(ev.block.clone()).or_default();
        log.total += 1;
        log.lines.push_back(ev.clone());
        if log.lines.len() > LOG_LINES {
            log.lines.pop_front();
        }
        let b = match self.blocks.iter().position(|b| b.id == ev.block) {
            Some(i) => &mut self.blocks[i],
            None => {
                self.blocks.push(BlockStatus {
                    id: ev.block.clone(),
                    state: BlockState::Running,
                    queued: 0,
                    inflight: 0,
                });
                self.blocks.last_mut().expect("just pushed")
            }
        };
        match &ev.kind {
            EventKind::Queued => b.queued += 1,
            EventKind::Started | EventKind::AwaitingApproval { .. } => {
                b.queued = b.queued.saturating_sub(1);
                b.inflight += 1;
                b.state = BlockState::Running;
            }
            EventKind::Finished => b.inflight = b.inflight.saturating_sub(1),
            // The failed job goes back to the front of the queue.
            EventKind::BlockPaused { error } => {
                b.inflight = b.inflight.saturating_sub(1);
                b.queued += 1;
                b.state = BlockState::PausedError {
                    error: error.clone(),
                };
            }
            EventKind::Cancelled { running } => {
                let n = if *running {
                    &mut b.inflight
                } else {
                    &mut b.queued
                };
                *n = n.saturating_sub(1);
            }
            EventKind::ToolRun { .. }
            | EventKind::Approved { .. }
            | EventKind::Rejected { .. }
            | EventKind::WorkflowChanged { .. }
            | EventKind::AiCall { .. }
            | EventKind::AiToolCall { .. }
            | EventKind::AiToolResult { .. }
            | EventKind::AiFinal { .. }
            | EventKind::AiKeep { .. }
            | EventKind::AiCache { .. }
            | EventKind::AiCliCost { .. }
            | EventKind::CalledWorkflow { .. }
            | EventKind::CalledBy { .. }
            // Counted at `Started`, which comes before it at a wait block too.
            | EventKind::AwaitingPlugin { .. }
            | EventKind::Resumed { rerun: false }
            | EventKind::ListenerExited { .. }
            | EventKind::PluginNotify { .. } => {}
            // The job goes back to the queue to run again.
            EventKind::Resumed { rerun: true } => {
                b.inflight = b.inflight.saturating_sub(1);
                b.queued += 1;
            }
        }
    }
}

/// Listens on a [`Context`] and queues its events for [`Bridge::run`].
pub struct Bridge {
    _listener: Registration,
    rx: mpsc::UnboundedReceiver<Event>,
}

impl Bridge {
    pub fn new(ctx: &Context) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let listener = ctx.listen(move |ev| {
            // The receiver is gone only when the UI closed; nothing to tell.
            let _ = tx.send(ev.clone());
        });
        Self {
            _listener: listener,
            rx,
        }
    }

    /// Waits for an event, folds in every event already queued, calls
    /// `publish` once, then waits `frame` before the next batch. Returns when
    /// the context is gone.
    pub async fn run(
        mut self,
        mut state: UiState,
        frame: Duration,
        mut publish: impl FnMut(&UiState),
    ) {
        while let Some(ev) = self.rx.recv().await {
            state.apply(&ev);
            while let Ok(ev) = self.rx.try_recv() {
                state.apply(&ev);
            }
            publish(&state);
            tokio::time::sleep(frame).await;
        }
    }

    /// Calls `on` with each event as it arrives, until the context is gone.
    pub async fn each(mut self, mut on: impl FnMut(Event)) {
        while let Some(ev) = self.rx.recv().await {
            on(ev);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use EventKind::*;

    fn ev(block: &str, kind: EventKind) -> Event {
        Event {
            time_ms: 0,
            job: "j".into(),
            block: block.into(),
            kind,
        }
    }

    #[component]
    fn Panel() -> Element {
        let open = use_signal(|| true);
        close_on_escape(open);
        rsx! { if open() { span { "data-role": "panel" } } }
    }

    #[component]
    fn Page() -> Element {
        use_context_provider(|| EscapePress(Signal::new(0)));
        rsx! { Panel {} }
    }

    /// G2c-7: Esc anywhere in the app shuts the "+ Thêm khối" drawer and the bell list.
    #[test]
    fn g2c7_esc_closes_what_is_open() {
        let mut dom = VirtualDom::new(Page);
        dom.rebuild_in_place();
        assert!(dioxus_ssr::render(&dom).contains("panel"), "open at first");
        // A panel with no Esc context (a test page, a window without the hook) stays as it is.
        let mut lone = VirtualDom::new(Panel);
        lone.rebuild_in_place();
        assert!(dioxus_ssr::render(&lone).contains("panel"));

        dom.in_scope(ScopeId::APP, || consume_context::<EscapePress>().press());
        dom.render_immediate(&mut dioxus_core::NoOpMutations);
        assert!(!dioxus_ssr::render(&dom).contains("panel"), "Esc closed it");
    }

    type Case<'a> = (
        &'a str,
        &'a [(&'a str, char)],
        &'a [(&'a str, usize, usize, bool)],
    );

    /// Events are (block, Q|S|F|P), P pausing with error "x". Expected rows
    /// are (block, queued, inflight, paused).
    #[test]
    fn v16_01_reducer_gives_the_ui_state_for_each_event_sequence() {
        #[rustfmt::skip]
        let cases: &[Case] = &[
            ("no events", &[], &[]),
            ("queued twice", &[("a", 'Q'), ("a", 'Q')], &[("a", 2, 0, false)]),
            ("queued, started", &[("a", 'Q'), ("a", 'S')], &[("a", 0, 1, false)]),
            ("full run", &[("a", 'Q'), ("a", 'S'), ("a", 'F')], &[("a", 0, 0, false)]),
            ("error requeues, pauses", &[("a", 'Q'), ("a", 'S'), ("a", 'P')], &[("a", 1, 0, true)]),
            ("start after pause runs", &[("a", 'Q'), ("a", 'S'), ("a", 'P'), ("a", 'S')], &[("a", 0, 1, false)]),
            ("first-seen order", &[("b", 'Q'), ("a", 'Q'), ("b", 'S')], &[("b", 0, 1, false), ("a", 1, 0, false)]),
            ("never below zero", &[("a", 'F'), ("a", 'S')], &[("a", 0, 1, false)]),
        ];
        for (name, events, want) in cases {
            let mut s = UiState::default();
            for (block, k) in *events {
                let kind = match k {
                    'Q' => Queued,
                    'S' => Started,
                    'F' => Finished,
                    _ => BlockPaused { error: "x".into() },
                };
                s.apply(&ev(block, kind));
            }
            let want: Vec<_> = want
                .iter()
                .map(|&(id, queued, inflight, paused)| BlockStatus {
                    id: id.into(),
                    state: if paused {
                        BlockState::PausedError { error: "x".into() }
                    } else {
                        BlockState::Running
                    },
                    queued,
                    inflight,
                })
                .collect();
            assert_eq!(s.blocks, want, "{name}");
        }
    }

    #[test]
    fn v28_03_each_block_keeps_its_newest_500_live_events_and_a_count() {
        let mut s = UiState::default();
        for i in 0..600 {
            s.apply(&Event {
                time_ms: i,
                ..ev("a", Queued)
            });
        }
        s.apply(&ev("b", Started));
        s.apply(&ev("", WorkflowChanged { revision: 1 }));
        let a = &s.logs["a"];
        assert_eq!((a.total, a.lines.len()), (600, LOG_LINES));
        assert_eq!(a.lines.front().unwrap().time_ms, 100);
        assert_eq!(a.lines.back().unwrap().time_ms, 599);
        assert_eq!(s.logs["b"].total, 1);
        assert!(!s.logs.contains_key(""));
    }

    #[test]
    fn workflow_changed_adds_no_block() {
        let mut s = UiState::default();
        s.apply(&ev("", WorkflowChanged { revision: 2 }));
        assert!(s.blocks.is_empty());
    }

    #[test]
    fn v16_02_a_frame_of_1000_events_is_one_update_with_the_last_event() {
        let ctx = Context::new();
        let bridge = Bridge::new(&ctx);
        for _ in 0..999 {
            ctx.emit(&ev("a", Queued));
        }
        ctx.emit(&ev(
            "a",
            BlockPaused {
                error: "last".into(),
            },
        ));
        drop(ctx);

        let mut updates = Vec::new();
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap()
            .block_on(bridge.run(UiState::default(), FRAME, |s| updates.push(s.clone())));

        assert_eq!(
            updates.len(),
            1,
            "1000 events in one frame must be one update"
        );
        let block = &updates[0].blocks[0];
        assert_eq!(block.queued, 1000);
        assert_eq!(
            block.state,
            BlockState::PausedError {
                error: "last".into()
            }
        );
    }
}
