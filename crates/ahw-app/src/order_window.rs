//! G16 A7 (items 16, 19, 20): one window per order. Opens it, keeps the list of open ones (at most 8,
//! remembered places, a question when the app quits with unsaved changes) and runs the plugin's
//! `tab cua-so-don <lenh>` commands for it. `order_view.rs` draws.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ahw_core::format::Display;
use ahw_core::order_window::{
    Files, Key, Open, OrderEdit, Places, Windows, command, parse_doc, parse_files, safe_to_open,
    stdin, too_big,
};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{FieldValue, run_json};
use ahw_core::plugins::PluginManager;
use ahw_core::settings::{SettingsStore, WindowState};
use chrono::NaiveDate;
use dioxus::desktop::tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use dioxus::desktop::tao::event::Event;
use dioxus::desktop::{
    Config, DesktopContext, WindowCloseBehaviour, WindowEvent, use_wry_event_handler,
};
use dioxus::prelude::*;
use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::display::DisplayCtx;
use crate::order_view::{Act, Load, OrderView};
use crate::shell::{theme_class, theme_name};
use crate::strings::t;
use crate::window;

/// What opening an order needs: where its plugin is and how to talk to it.
#[derive(Clone)]
pub struct OrderOpen {
    pub plugin: String,
    pub dir: PathBuf,
    /// The Orders tab's own command; the window's commands are derived from it.
    pub tab: Vec<String>,
    pub source: String,
    pub id: String,
    /// The code shown in the title while the order loads (the first cell of its row).
    pub code: String,
    /// The names of the table's columns: the cell names of the grey blocks of a source not opened before.
    pub labels: Vec<String>,
    pub manager: Option<Arc<PluginManager>>,
    /// How the AI tab reaches the workflows (G17 item 24); `None` draws no AI tab.
    pub ai: Option<crate::order_ai::AiEnv>,
    pub settings: Arc<SettingsStore>,
    /// Opened for the AI tab (from the coordinator or the bell).
    pub ai_first: bool,
}

impl PartialEq for OrderOpen {
    fn eq(&self, o: &Self) -> bool {
        (&self.plugin, &self.source, &self.id, &self.tab) == (&o.plugin, &o.source, &o.id, &o.tab)
            && self.manager.as_ref().map(Arc::as_ptr) == o.manager.as_ref().map(Arc::as_ptr)
            && Arc::ptr_eq(&self.settings, &o.settings)
    }
}

impl OrderOpen {
    fn key(&self) -> Key {
        (self.plugin.clone(), self.source.clone(), self.id.clone())
    }

    fn title(&self) -> String {
        let code = if self.code.is_empty() {
            &self.id
        } else {
            &self.code
        };
        format!("{} {code}", t("order.window"))
    }

    /// Starts `lenh` off the UI thread.
    pub(crate) fn start(
        &self,
        lenh: &'static str,
        extra: Value,
        secs: u64,
    ) -> tokio::task::JoinHandle<Result<Value, String>> {
        let (m, plugin, dir) = (self.manager.clone(), self.plugin.clone(), self.dir.clone());
        let cmd = command(&self.tab, lenh);
        let input = stdin(&self.source, &self.id, extra);
        tokio::task::spawn_blocking(move || {
            let cmd = cmd.ok_or("not the Orders tab")?;
            let env = match &m {
                Some(m) => m.process_env(&plugin)?,
                None => ProcessEnv::default(),
            };
            run_json(&dir, &cmd, &input, &env, Duration::from_secs(secs)).map_err(|e| e.to_string())
        })
    }

    pub(crate) async fn call(
        &self,
        lenh: &'static str,
        extra: Value,
        secs: u64,
    ) -> Result<Value, String> {
        self.start(lenh, extra, secs)
            .await
            .map_err(|e| e.to_string())?
            .map_err(vi_error)
    }
}

/// An order of the main table was saved in its window: the table refreshes that source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    pub plugin: String,
    pub source: String,
    pub id: String,
}

fn bus() -> &'static broadcast::Sender<Saved> {
    static BUS: OnceLock<broadcast::Sender<Saved>> = OnceLock::new();
    BUS.get_or_init(|| broadcast::channel(16).0)
}

pub fn subscribe() -> broadcast::Receiver<Saved> {
    bus().subscribe()
}

struct Handle {
    win: DesktopContext,
    /// Set by the list to make this window close; the window looks every 100 ms.
    kill: Rc<Cell<bool>>,
    /// Set to make the window show its AI tab.
    ai: Rc<Cell<bool>>,
}

/// Section titles and cell names of a form seen before.
type Layout = Vec<(String, Vec<String>)>;

thread_local! {
    // The windows of one app all run on its main thread.
    static WINDOWS: RefCell<Windows> = RefCell::new(Windows::default());
    static HANDLES: RefCell<BTreeMap<Key, Handle>> = const { RefCell::new(BTreeMap::new()) };
    static SEEN: RefCell<BTreeMap<String, Layout>> = const { RefCell::new(BTreeMap::new()) };
    static PLACES: RefCell<Option<Places>> = const { RefCell::new(None) };
}

fn places_path() -> PathBuf {
    crate::data_dir().join("order-windows.json")
}

/// Titles of the order windows with unsaved changes, for the question when the app quits (item 16.4).
pub fn unsaved() -> Vec<String> {
    WINDOWS.with(|w| w.borrow().unsaved())
}

/// Closes every order window for good when the app quits; they only hide on close, so one left
/// open would keep the process alive after the main window is gone.
pub fn close_all() {
    HANDLES.with(|h| {
        for h in h.borrow().values() {
            h.win.set_close_behavior(WindowCloseBehaviour::WindowCloses);
            h.win.close();
        }
    });
}

/// Opens the window of the order, or brings the one it has to the front.
pub fn open(o: OrderOpen) -> Result<(), String> {
    let key = o.key();
    match WINDOWS.with(|w| w.borrow().request(&key)) {
        Open::Focus => {
            HANDLES.with(|h| {
                if let Some(h) = h.borrow().get(&key) {
                    h.win.set_visible(true);
                    h.win.set_minimized(false);
                    h.win.set_focus();
                    if o.ai_first {
                        h.ai.set(true);
                    }
                }
            });
            Ok(())
        }
        Open::Full => Err(t("order.full").to_owned()),
        Open::New { evict } => {
            if let Some(old) = evict {
                HANDLES.with(|h| {
                    if let Some(h) = h.borrow().get(&old) {
                        h.kill.set(true);
                    }
                });
            }
            let main = dioxus::desktop::window();
            WINDOWS.with(|w| w.borrow_mut().add(key.clone(), &o.title()));
            let n = WINDOWS.with(|w| w.borrow().len());
            let at = PLACES.with(|p| {
                let mut p = p.borrow_mut();
                let places = p.get_or_insert_with(|| Places::load(&places_path()));
                let screen = window::primary_area(&main);
                places
                    .pick(&key, n - 1)
                    .map(|a| screen.map_or(a, |s| ahw_core::order_window::fit(a, s)))
            });
            let cfg = window::with_dev_profile(Config::new())
                .with_window(builder(&o.title(), at))
                .with_menu(None)
                .with_close_behaviour(WindowCloseBehaviour::WindowHides);
            let dom = VirtualDom::new_with_props(OrderRoot, OrderRootProps { o });
            drop(main.new_window(dom, cfg));
            Ok(())
        }
    }
}

fn builder(title: &str, at: Option<WindowState>) -> dioxus::desktop::WindowBuilder {
    let b = dioxus::desktop::WindowBuilder::new()
        .with_title(title)
        .with_window_icon(window::app_icon())
        .with_decorations(false)
        .with_min_inner_size(LogicalSize::new(480.0, 420.0));
    match at {
        Some(a) => b
            .with_inner_size(PhysicalSize::new(a.width, a.height))
            .with_position(PhysicalPosition::new(a.x, a.y)),
        None => b.with_inner_size(LogicalSize::new(1180.0, 760.0)),
    }
}

fn layout_of(doc: &ahw_core::order_window::OrderDoc) -> Vec<(String, Vec<String>)> {
    (doc.form.groups.iter())
        .map(|g| {
            (
                g.title.clone(),
                g.fields.iter().map(|f| f.label.clone()).collect(),
            )
        })
        .collect()
}

/// An error of the plugin run, in Vietnamese: the plugin's own words when it said something.
pub(crate) fn vi_error(e: String) -> String {
    if e.starts_with("timed out") {
        t("order.err_timeout").to_owned()
    } else if let Some((_, why)) = e
        .strip_prefix("exited with code ")
        .and_then(|r| r.split_once(": "))
    {
        if why.trim().is_empty() {
            t("order.err_exit").to_owned()
        } else {
            why.trim().to_owned()
        }
    } else if e.starts_with("the result is not") {
        t("order.err_shape").to_owned()
    } else {
        e
    }
}

/// Whether the window must ask before it closes: a change not saved, a save running, a file going up.
pub(crate) fn must_ask(dirty: bool, saving: bool, uploading: bool) -> bool {
    dirty || saving || uploading
}

pub(crate) fn open_path(path: &str) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    // Only an absolute path of a safe kind, without `..`, reaches the default program.
    let p = std::path::Path::new(path);
    let plain = p.is_absolute()
        && !p
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir));
    if !plain || !safe_to_open(path) {
        return;
    }
    if let Err(e) = std::process::Command::new(program).arg(path).spawn() {
        // shortcut: printed only, until the notification bell (V33) can show it.
        eprintln!("{program} {path}: {e}");
    }
}

fn announce_text(key: &'static str, name: &str) -> String {
    t(key).replace("{name}", name)
}

/// The window of one order.
#[component]
pub fn OrderRoot(o: OrderOpen) -> Element {
    let win = dioxus::desktop::window();
    let key = o.key();
    let source = o.source.clone();
    let mut look = use_signal(|| o.settings.get());
    use_context_provider(|| DisplayCtx(Signal::new(Display::now(&o.settings.get()))));
    use_context_provider(|| crate::order_ai::AiCtx(o.ai.clone()));
    let first_layout = {
        let (source, labels) = (source.clone(), o.labels.clone());
        move || {
            SEEN.with(|s| s.borrow().get(&source).cloned())
                .unwrap_or_else(|| vec![(String::new(), labels.clone())])
        }
    };
    let mut load = use_signal(|| Load::Loading(first_layout()));
    let mut veil = use_signal(|| None::<Layout>);
    let mut active = use_signal(|| 0usize);
    let mut edit = use_signal(OrderEdit::default);
    let mut files = use_signal(Files::default);
    let uploading = use_signal(Vec::<String>::new);
    let mut status = use_signal(|| None::<(bool, String)>);
    let mut saving = use_signal(|| false);
    let mut ask = use_signal(|| false);
    let mut open = use_signal(|| None::<String>);
    let mut filter = use_signal(String::new);
    let mut cursor = use_signal(|| None::<NaiveDate>);
    let mut slide = use_signal(|| 0i8);
    let mut restored = use_signal(String::new);
    let mut announce = use_signal(String::new);
    let kill = use_hook(|| Rc::new(Cell::new(false)));
    let ask_ai = use_hook(|| Rc::new(Cell::new(false)));
    let mut show_ai = use_signal(|| u32::from(o.ai_first));

    // The window is in the list from `open`; its handle goes there now.
    {
        let (key, win, kill) = (key.clone(), win.clone(), kill.clone());
        let ai = ask_ai.clone();
        use_hook(move || {
            win.set_close_behavior(WindowCloseBehaviour::WindowHides);
            HANDLES.with(|h| h.borrow_mut().insert(key, Handle { win, kill, ai }));
        });
    }
    {
        let key = key.clone();
        use_drop(move || {
            HANDLES.with(|h| h.borrow_mut().remove(&key));
            WINDOWS.with(|w| w.borrow_mut().remove(&key));
        });
    }

    let (theme, accent) = {
        let s = look.read();
        (s.theme, s.accent.clone())
    };
    let o2 = o.clone();
    let fill = use_callback(move |()| {
        let o = o2.clone();
        load.set(Load::Loading(first_layout()));
        spawn(async move {
            let (doc, list) = (
                o.start("doc", json!({}), 150),
                o.start("tep-ds", json!({}), 150),
            );
            let doc = doc.await.map_err(|e| e.to_string()).and_then(|r| r);
            let list = list.await.map_err(|e| e.to_string()).and_then(|r| r);
            match doc.and_then(|v| parse_doc(&v, &o.dir)) {
                Ok(d) => {
                    SEEN.with(|s| s.borrow_mut().insert(o.source.clone(), layout_of(&d)));
                    WINDOWS.with(|w| {
                        w.borrow_mut()
                            .set_title(&o.key(), &format!("{} {}", t("order.window"), d.code))
                    });
                    match list {
                        Ok(v) => files.set(Files {
                            list: parse_files(&v),
                            pending: None,
                        }),
                        Err(e) => status.set(Some((true, vi_error(e)))),
                    }
                    let grey = match &*load.peek() {
                        Load::Loading(g) => g.clone(),
                        _ => Vec::new(),
                    };
                    load.set(Load::Ready(Box::new(d)));
                    // Keep the main orders table in sync if this order changed externally on SharePoint.
                    let _ = bus().send(Saved {
                        plugin: o.plugin.clone(),
                        source: o.source.clone(),
                        id: o.id.clone(),
                    });
                    // The grey blocks fade away over the real cells for a moment (item 17.3).
                    veil.set(Some(grey));
                    spawn(async move {
                        tokio::time::sleep(Duration::from_millis(450)).await;
                        veil.set(None);
                    });
                }
                Err(e) => load.set(Load::Failed(e)),
            }
        });
    });
    use_hook(move || fill.call(()));
    {
        let settings = o.settings.clone();
        use_hook(move || {
            spawn(crate::shell::follow_settings(
                settings.subscribe(),
                move |s| look.set(s.clone()),
            ));
        });
    }

    let title = match &*load.read() {
        Load::Ready(d) if !d.code.is_empty() => format!("{} {}", t("order.window"), d.code),
        _ => o.title(),
    };
    let dirty = match &*load.read() {
        Load::Ready(d) => edit.read().dirty(&d.form),
        _ => false,
    };
    let flag = must_ask(dirty, saving(), !uploading.read().is_empty());
    {
        let key = key.clone();
        use_effect(use_reactive!(
            |flag| WINDOWS.with(|w| w.borrow_mut().set_dirty(&key, flag))
        ));
    }

    // Closes for good: a deletion still waiting becomes final, the place is kept (item 16.4).
    let shut = {
        let (o, win, key) = (o.clone(), win.clone(), key.clone());
        use_callback(move |()| {
            if let Some(f) = files.write().finish() {
                let o = o.clone();
                // Detached: the window is gone before the plugin answers.
                std::thread::spawn(move || {
                    let _ = tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .map(|rt| {
                            rt.block_on(async {
                                o.call("tep-xoa", json!({ "ten": f.name }), 150).await
                            })
                        });
                });
            }
            // A maximised window would remember a size that fills the screen: only a normal one is kept.
            if let Some(at) = window::current(&win).filter(|_| !win.is_maximized()) {
                PLACES.with(|p| {
                    if let Some(p) = p.borrow_mut().as_mut() {
                        p.put(&key, at);
                        p.save(&places_path());
                    }
                });
            }
            WINDOWS.with(|w| w.borrow_mut().remove(&key));
            win.set_close_behavior(WindowCloseBehaviour::WindowCloses);
            win.close();
        })
    };

    let (o3, win2) = (o.clone(), win.clone());
    let on_act = use_callback(move |a: Act| {
        let o = o3.clone();
        match a {
            Act::Set(n, v) => edit.write().set(&n, v),
            Act::Time(n, raw) => {
                let Load::Ready(d) = &*load.read() else {
                    return;
                };
                let f = d
                    .form
                    .groups
                    .iter()
                    .flat_map(|g| &g.fields)
                    .find(|f| f.name == n);
                let now = f.map(|f| edit.read().value(f).clone());
                if let Some(FieldValue::DateTime(dt)) = now {
                    let time = if raw.is_empty() {
                        Some(chrono::NaiveTime::MIN)
                    } else {
                        chrono::NaiveTime::parse_from_str(&raw, "%H:%M").ok()
                    };
                    if let Some(time) = time {
                        edit.write()
                            .set(&n, FieldValue::DateTime(dt.date().and_time(time)));
                    }
                }
            }
            Act::Toggle(n, v) => {
                let Load::Ready(d) = &*load.read() else {
                    return;
                };
                let Some(f) = d
                    .form
                    .groups
                    .iter()
                    .flat_map(|g| &g.fields)
                    .find(|f| f.name == n)
                else {
                    return;
                };
                let mut now = match edit.read().value(f) {
                    FieldValue::Many(m) => m.clone(),
                    _ => Vec::new(),
                };
                match now.iter().position(|x| *x == v) {
                    Some(i) => {
                        now.remove(i);
                    }
                    None => now.push(v),
                }
                edit.write().set(&n, FieldValue::Many(now));
            }
            Act::Open(x) => {
                open.set(x);
                active.set(0);
                filter.set(String::new());
                cursor.set(None);
                slide.set(0);
            }
            Act::Filter(s) => {
                filter.set(s);
                active.set(0);
            }
            Act::Active(i) => active.set(i),
            Act::Cursor(d, s) => {
                cursor.set(Some(d));
                slide.set(s);
            }
            Act::Save => {
                if saving() {
                    return;
                }
                let Load::Ready(d) = &*load.read() else {
                    return;
                };
                if !d.can_edit || !edit.read().dirty(&d.form) {
                    return;
                }
                let Some(cells) = edit.write().payload(&d.form) else {
                    return;
                };
                let count = edit.read().count(&d.form);
                saving.set(true);
                status.set(None);
                spawn(async move {
                    match o.call("luu", json!({ "cot": cells }), 330).await {
                        Ok(_) => {
                            if let Load::Ready(d) = &mut *load.write() {
                                edit.write().commit(&mut d.form);
                            }
                            let text = t("order.saved")
                                .replace("{n}", "1")
                                .replace("{m}", &count.to_string());
                            status.set(Some((false, text)));
                            // The row of the main table follows (item 16.4).
                            let _ = bus().send(Saved {
                                plugin: o.plugin.clone(),
                                source: o.source.clone(),
                                id: o.id.clone(),
                            });
                        }
                        Err(e) => status.set(Some((true, e))),
                    }
                    saving.set(false);
                });
            }
            Act::Close => {
                if flag {
                    ask.set(true);
                    // The OS close hides the window right after this handler, so it is shown again a moment later.
                    let w = win2.clone();
                    spawn(async move {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        w.set_visible(true);
                        w.set_minimized(false);
                        w.set_focus();
                    });
                } else if !ask() {
                    shut.call(());
                }
            }
            Act::Keep => ask.set(false),
            Act::Discard => {
                ask.set(false);
                shut.call(());
            }
            Act::Retry => fill.call(()),
            Act::Remove(name) => {
                let removed = files.write().remove(&name);
                if let Some(done) = removed {
                    let o = o.clone();
                    spawn(async move {
                        if let Err(e) = o.call("tep-xoa", json!({ "ten": done.name }), 150).await {
                            status.set(Some((true, e)));
                            refresh_files(&o, files).await;
                        }
                    });
                }
                announce.set(announce_text("order.deleted", &name));
            }
            Act::Undo => {
                if let Some(name) = files.write().undo() {
                    announce.set(announce_text("order.restored", &name));
                    restored.set(name);
                }
            }
            Act::Pause(on) => files.write().pause(on),
            Act::PickFiles => {
                // Asked off the window's event loop, so the other windows stay alive meanwhile.
                spawn(async move {
                    let picked = rfd::AsyncFileDialog::new()
                        .set_title(t("order.add_file"))
                        .pick_files()
                        .await;
                    if let Some(picked) = picked {
                        let paths = picked.iter().map(|f| f.path().to_path_buf()).collect();
                        add_files(o, paths, files, uploading, status).await;
                    }
                });
            }
            Act::AddFiles(paths) => {
                spawn(add_files(o, paths, files, uploading, status));
            }
            Act::OpenFile(path) => {
                spawn(async move {
                    match o.call("tep-mo", json!({ "duong_dan": path }), 150).await {
                        Ok(v) => {
                            match v.get("duong_dan_may").and_then(Value::as_str) {
                                // Never run code with the default program: show the folder instead.
                                Some(p) if !safe_to_open(p) => status
                                    .set(Some((true, t("order.err_unsafe").replace("{name}", p)))),
                                Some(p) => open_path(p),
                                None => {}
                            }
                        }
                        Err(e) => status.set(Some((true, e))),
                    }
                });
            }
            Act::Drag => win2.drag(),
            Act::Minimize => win2.set_minimized(true),
            Act::Maximize => win2.toggle_maximized(),
        }
    });

    // The 100 ms beat: the undo count, and a close asked by the list (the eighth window making room).
    {
        let (o, kill, ask_ai) = (o.clone(), kill.clone(), ask_ai.clone());
        use_future(move || {
            let (o, kill, ask_ai) = (o.clone(), kill.clone(), ask_ai.clone());
            async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    if ask_ai.take() {
                        *show_ai.write() += 1;
                    }
                    // The list asked this window to close to make room; a window with something unsaved stays.
                    if kill.take() {
                        let working = saving.peek().to_owned() || !uploading.peek().is_empty();
                        let unsaved_edit =
                            matches!(&*load.peek(), Load::Ready(d) if edit.peek().dirty(&d.form));
                        if !must_ask(unsaved_edit, working, false) {
                            shut.call(());
                        }
                    }
                    if files.peek().pending.is_some() {
                        let done = files.write().tick(100);
                        if let Some(f) = done {
                            let o = o.clone();
                            spawn(async move {
                                if let Err(e) =
                                    o.call("tep-xoa", json!({ "ten": f.name }), 150).await
                                {
                                    status.set(Some((true, e)));
                                }
                            });
                        }
                    }
                }
            }
        });
    }
    // The OS close (Alt+F4, the task bar) asks first when something is unsaved.
    {
        let id = win.id();
        use_wry_event_handler(move |event, _| {
            if let Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } = event
                && *window_id == id
            {
                on_act.call(Act::Close);
            }
        });
    }

    rsx! {
        style { {crate::APP_CSS} }
        div { "data-theme": theme_name(theme), class: theme_class(theme), style: crate::settings::accent_style(theme, &accent),
            OrderView {
                show_ai: show_ai(),
                title,
                load: load(),
                edit: edit(),
                files: files(),
                uploading: uploading(),
                status: status(),
                saving: saving(),
                ask: ask(),
                open: open(),
                filter: filter(),
                cursor: cursor(),
                slide: slide(),
                active: active(),
                veil: veil(),
                restored: restored(),
                announce: announce(),
                chat: Some(o.clone()),
                on_act,
            }
        }
    }
}

/// Reads the list of attachments again; a file whose deletion still waits stays out of it.
async fn refresh_files(o: &OrderOpen, mut files: Signal<Files>) {
    if let Ok(v) = o.call("tep-ds", json!({}), 150).await {
        let mut list = parse_files(&v);
        if let Some(p) = &files.peek().pending {
            list.retain(|f| f.name != p.file.name);
        }
        files.write().list = list;
    }
}

/// Sends files to the order at once (item 18.6): they are not part of Save.
async fn add_files(
    o: OrderOpen,
    paths: Vec<PathBuf>,
    mut files: Signal<Files>,
    mut uploading: Signal<Vec<String>>,
    mut status: Signal<Option<(bool, String)>>,
) {
    // The disk is asked off the UI thread; folders and unreadable paths are refused with the reason.
    let checked = tokio::task::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|p| {
                let name = p
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let meta = std::fs::metadata(&p).map_err(|e| e.to_string());
                (name, p, meta)
            })
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    let mut ok = Vec::new();
    let mut refused = Vec::new();
    for (name, p, meta) in checked {
        match meta {
            Ok(m) if !m.is_file() => refused.push(format!("{name}: không phải tệp")),
            Ok(m) => match too_big(&name, m.len()) {
                Some(why) => refused.push(why),
                None => ok.push((name, p)),
            },
            Err(e) => refused.push(format!("{name}: {e}")),
        }
    }
    if !refused.is_empty() {
        status.set(Some((true, refused.join(" · "))));
    }
    if ok.is_empty() {
        return;
    }
    uploading.write().extend(ok.iter().map(|(n, _)| n.clone()));
    {
        let names: Vec<_> = ok.iter().map(|(n, _)| n.clone()).collect();
        let tep: Vec<String> = ok
            .iter()
            .map(|(_, p)| p.to_string_lossy().into_owned())
            .collect();
        let sent = o.call("tep-them", json!({ "tep": tep }), 330).await;
        uploading.write().retain(|n| !names.contains(n));
        // A failure half way names the files already attached: the list is read again either way.
        if sent.is_err() {
            refresh_files(&o, files).await;
        }
        match sent {
            Ok(v) => {
                let skipped: Vec<String> = (v
                    .get("bo_qua")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten())
                .filter_map(|x| x.get("ly_do").and_then(Value::as_str).map(str::to_owned))
                .collect();
                if !skipped.is_empty() {
                    status.set(Some((true, skipped.join(" · "))));
                }
                let added: Vec<String> = (v
                    .get("da_dinh")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten())
                .filter_map(|x| x.get("ten").and_then(Value::as_str).map(str::to_owned))
                .collect();
                refresh_files(&o, files).await;
                for f in &mut files.write().list {
                    f.fresh = added.contains(&f.name);
                }
            }
            Err(e) => status.set(Some((true, e))),
        }
    }
}

/// "Thoát" with order windows that still have unsaved changes: lists them (item 16.4).
#[component]
pub fn QuitUnsaved(titles: Vec<String>, on_answer: EventHandler<bool>) -> Element {
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/50", "data-role": "order-quit-backdrop",
            div {
                class: "w-[24rem] max-w-[92vw] rounded-xl bg-[var(--surface)] p-5 shadow-lg ring-1 ring-[var(--border-c)]",
                role: "alertdialog",
                "aria-modal": "true",
                "aria-labelledby": "order-quit-title",
                h2 { id: "order-quit-title", class: "text-base font-semibold", {t("order.quit_title")} }
                p { class: "mt-1 text-sm text-[var(--text-muted)]", {t("order.quit_text")} }
                ul { class: "mt-2 list-disc pl-5 text-sm", "data-role": "order-quit-list",
                    for (i, name) in titles.iter().enumerate() {
                        li { key: "{i}", {name.clone()} }
                    }
                }
                div { class: "mt-4 flex justify-end gap-2",
                    button {
                        class: "rounded-lg border border-[var(--border-c)] px-3 py-1.5 text-sm hover:bg-[var(--hover-bg)]",
                        r#type: "button",
                        "data-role": "order-quit-go",
                        onclick: move |_| on_answer.call(true),
                        {t("order.quit_go")}
                    }
                    button {
                        class: "rounded-lg bg-[var(--accent-c)] px-3 py-1.5 text-sm font-semibold text-[var(--accent-fg)]",
                        r#type: "button",
                        "data-role": "order-quit-back",
                        onclick: move |_| on_answer.call(false),
                        {t("order.quit_back")}
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_quit_box_lists_every_unsaved_order() {
        #[component]
        fn Root() -> Element {
            rsx! { QuitUnsaved { titles: vec!["Đơn 1".to_owned(), "Đơn 2".to_owned()], on_answer: |_| {} } }
        }
        let mut dom = VirtualDom::new(Root);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(
            h.contains("role=\"alertdialog\"") && h.contains("Đơn 1") && h.contains("Đơn 2"),
            "{h}"
        );
        assert!(h.contains("Quay lại") && h.contains("Thoát"), "{h}");
    }

    #[test]
    fn a_window_cannot_open_without_the_orders_tab_command() {
        // The commands are derived from `tab don`; any other tab has no order window.
        let tab = vec![
            "teams-plugin.exe".to_owned(),
            "tab".to_owned(),
            "bao-gia".to_owned(),
        ];
        assert!(command(&tab, "doc").is_none());
    }

    #[test]
    fn the_unsaved_flag_covers_edits_a_running_save_and_an_upload() {
        assert!(!must_ask(false, false, false));
        for flag in [
            (true, false, false),
            (false, true, false),
            (false, false, true),
        ] {
            assert!(must_ask(flag.0, flag.1, flag.2), "{flag:?}");
        }
    }

    #[test]
    fn plugin_errors_read_in_vietnamese() {
        assert!(vi_error("timed out after 150 s".into()).contains("Hết giờ"));
        assert_eq!(
            vi_error("exited with code 1: Đơn bị khóa".into()),
            "Đơn bị khóa"
        );
        assert_eq!(vi_error("exited with code 1: ".into()), "Plugin báo lỗi.");
        assert!(vi_error("the result is not JSON: x".into()).contains("không đọc được"));
        assert_eq!(vi_error("Lỗi riêng".into()), "Lỗi riêng");
    }
}
