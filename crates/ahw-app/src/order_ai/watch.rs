//! The watchdog of the app (G32 items 16 to 29): a thread that counts how long the turns of the
//! orders work and has a long one looked at, one at a time. What it finds goes to the hub, which
//! shows it while the turn runs; nothing here reaches the session or Teams.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::Teams;
use ahw_core::donai::watchdog::{Clock, Deps, Kind, Turn, look};
use ahw_core::format::machine_offset_min;
use ahw_core::plugins::PluginManager;
use ahw_core::quy_trinh::tro_ly::Ask;

use super::hub::OrderAi;
use super::intake::Plugin;
use crate::order_beat::now_ms;

const TICK: Duration = Duration::from_secs(5);

pub struct Watch {
    data_dir: PathBuf,
    ctx: Context,
    hub: Arc<OrderAi>,
    ask: Arc<dyn Ask>,
    clock: Mutex<Clock>,
    /// A look runs.
    looking: AtomicBool,
}

/// Lets the next look run, also when this one panics.
struct Free(Arc<Watch>);

impl Drop for Free {
    fn drop(&mut self) {
        self.0.looking.store(false, Ordering::SeqCst);
    }
}

impl Watch {
    pub fn new(data_dir: &Path, ctx: Context, hub: Arc<OrderAi>, ask: Arc<dyn Ask>) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            ctx,
            hub,
            ask,
            clock: Mutex::default(),
            looking: AtomicBool::new(false),
        }
    }

    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.looking.load(Ordering::SeqCst)
    }

    /// Counts, and starts the look that is due. The time counts with the switch off too, so
    /// turning it on finds a turn that already runs.
    pub fn tick(self: &Arc<Self>, now_ms: u64, plugin: Option<Plugin>) {
        let mut clock = self.clock.lock().unwrap_or_else(|e| e.into_inner());
        clock.tick(now_ms, &self.hub.turns());
        let settings = Settings::load(&self.data_dir);
        if !settings.watch || self.looking.load(Ordering::SeqCst) {
            return;
        }
        let Some((turn, minutes)) = clock.due(settings.watch_min) else {
            return;
        };
        self.looking.store(true, Ordering::SeqCst);
        let free = Free(Arc::clone(self));
        std::thread::spawn(move || free.0.look(&turn, minutes, plugin));
    }

    fn look(&self, turn: &Turn, minutes: u64, plugin: Option<Plugin>) {
        let teams = OrderRef::from_key(&turn.key)
            .zip(plugin)
            .filter(|(order, (id, _))| order.plugin == *id)
            .map(|(order, (_, run))| Teams::new(run, order));
        let known: Vec<Kind> = (self.hub.watched(&turn.key).iter())
            .map(|f| f.kind)
            .collect();
        let deps = Deps {
            data_dir: &self.data_dir,
            ask: &*self.ask,
            teams: teams.as_ref(),
            redactor: &crate::assistant::redactor_of(&self.ctx),
            offset_min: machine_offset_min(),
        };
        match look(&deps, turn, minutes, &known) {
            Ok(found) => self.hub.found(turn, found),
            // Its line is in the log; the PO is not told (item 27).
            Err(e) => eprintln!("watch: {e}"),
        }
    }
}

/// Starts the thread; it ends with the app.
pub fn start(data_dir: &Path, ctx: Context, hub: Arc<OrderAi>, manager: Arc<PluginManager>) {
    let ask = crate::quy_trinh::Installed(data_dir.join("donai").join("canh"));
    let watch = Arc::new(Watch::new(data_dir, ctx, hub, Arc::new(ask)));
    std::thread::spawn(move || {
        loop {
            watch.tick(now_ms(), super::teams_plugin(&manager));
            std::thread::sleep(TICK);
        }
    });
}
