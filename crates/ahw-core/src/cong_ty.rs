//! The companies this app works for (G30): each has a knowledge store and a data store, how to
//! reach them, and the orders that are its own. The list is `<data>/cong-ty.json`; a key is only in
//! the key store. A store plugin runs for one company at a time and gets no other connection.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::ai::tool;
use crate::context::Context;
use crate::donai::locked;
use crate::donai::order::OrderRef;
use crate::plugin::SettingDecl;
use crate::plugin_settings::{self, ProcessEnv, env_name, secret_name};
use crate::plugins::PluginManager;
use crate::secrets::SecretStore;
use crate::store::write_atomic;

/// The settings a store plugin has for its connection: a plugin with all three is one.
const ADDRESS: &str = "may_chu";
const KEY: &str = "khoa_truy_cap";
const CERT: &str = "chung_chi";

/// The argument the app adds to a store tool to name the company. The `ahw_` keeps it apart from the
/// arguments of the plugin: the store of OHTA has a `cong_ty` of its own, a customer.
pub const ARG: &str = "ahw_cong_ty";

const FILE: &str = "cong-ty.json";
const VERSION: u32 = 1;

/// Where a store is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "noi", rename_all = "snake_case")]
pub enum Place {
    /// A server, reached through a store plugin.
    Chu {
        plugin: String,
        dia_chi: String,
        #[serde(default)]
        chung_chi: String,
    },
    /// The data store that is where the knowledge store is.
    Cung,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Company {
    /// Given by the app and never changed: names may change.
    pub ma: String,
    pub ten: String,
    /// What the store says of itself.
    #[serde(default)]
    pub nganh: String,
    #[serde(default)]
    pub ma_kho: Option<String>,
    /// How the names of its own plugins and skills begin, such as `ohta`.
    #[serde(default)]
    pub tien_to: Option<String>,
    pub tri_thuc: Place,
    pub du_lieu: Place,
}

impl Company {
    /// A company whose data store is where its knowledge store is.
    pub fn new(ten: &str, tri_thuc: Place) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = format!("{ten}\0{now}\0{}", std::process::id());
        let hash = Sha256::digest(seed.as_bytes());
        Self {
            ma: hash.iter().take(6).map(|b| format!("{b:02x}")).collect(),
            ten: ten.trim().to_owned(),
            nganh: String::new(),
            ma_kho: None,
            tien_to: None,
            tri_thuc,
            du_lieu: Place::Cung,
        }
    }
}

/// How many lists and orders lost their company.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gone {
    pub sources: usize,
    pub orders: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    ban: u32,
    /// The company on the store tabs.
    #[serde(default)]
    pub dang_xem: Option<String>,
    pub ds: Vec<Company>,
    /// Plugin, order list, company.
    #[serde(default)]
    pub nguon: Vec<(String, String, String)>,
    /// Order key and company, of the orders that were given one of their own.
    #[serde(default)]
    pub don: Vec<(String, String)>,
    /// The company of every list that was there before there were companies, until
    /// [`Book::name_sources`] has their names.
    #[serde(default)]
    pub nguon_cu: Option<String>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            ban: VERSION,
            dang_xem: None,
            ds: Vec::new(),
            nguon: Vec::new(),
            don: Vec::new(),
            nguon_cu: None,
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl Book {
    /// By its id or its name.
    pub fn find(&self, which: &str) -> Option<&Company> {
        (self.ds.iter().find(|c| c.ma == which))
            .or_else(|| self.ds.iter().find(|c| same(&c.ten, which)))
    }

    /// The company on the store tabs: the chosen one, else the first.
    pub fn shown(&self) -> Option<&Company> {
        (self.dang_xem.as_deref())
            .and_then(|ma| self.ds.iter().find(|c| c.ma == ma))
            .or(self.ds.first())
    }

    /// The company of an order: its own choice, else that of its list. `None` is never guessed at.
    pub fn of_order(&self, order: &OrderRef) -> Option<&Company> {
        let key = order.key();
        let own = self.don.iter().find(|d| d.0 == key).map(|d| &d.1);
        let list = || {
            (self.nguon.iter())
                .find(|n| (&n.0, &n.1) == (&order.plugin, &order.source))
                .map(|n| &n.2)
        };
        let ma = own.or_else(list).or(self.nguon_cu.as_ref())?;
        self.ds.iter().find(|c| c.ma == *ma)
    }

    fn known(&self, ma: Option<&str>) -> Result<Option<String>, String> {
        match ma {
            None => Ok(None),
            Some(ma) if self.ds.iter().any(|c| c.ma == ma) => Ok(Some(ma.to_owned())),
            Some(_) => Err("không có công ty này trong danh sách".to_owned()),
        }
    }

    pub fn set_source(
        &mut self,
        plugin: &str,
        source: &str,
        ma: Option<&str>,
    ) -> Result<(), String> {
        let ma = self.known(ma)?;
        self.nguon
            .retain(|n| (n.0.as_str(), n.1.as_str()) != (plugin, source));
        if let Some(ma) = ma {
            self.nguon.push((plugin.to_owned(), source.to_owned(), ma));
        }
        Ok(())
    }

    /// `None`: it follows its list again.
    pub fn set_order(&mut self, order: &OrderRef, ma: Option<&str>) -> Result<(), String> {
        let ma = self.known(ma)?;
        let key = order.key();
        self.don.retain(|d| d.0 != key);
        if let Some(ma) = ma {
            self.don.push((key, ma));
        }
        Ok(())
    }

    /// The lists there were before there were companies, now that they can be named. A list made
    /// later belongs to nobody.
    pub fn name_sources(&mut self, plugin: &str, sources: &[String]) {
        let Some(ma) = self.nguon_cu.take() else {
            return;
        };
        for source in sources {
            let named = (self.nguon.iter()).any(|n| (&*n.0, &n.1) == (plugin, source));
            if !named {
                self.nguon
                    .push((plugin.to_owned(), source.clone(), ma.clone()));
            }
        }
    }

    pub fn add(&mut self, company: Company) -> Result<(), String> {
        self.free_name(&company.ten, &company.ma)?;
        self.ds.push(company);
        Ok(())
    }

    fn free_name(&self, ten: &str, but: &str) -> Result<(), String> {
        if ten.trim().is_empty() {
            return Err("tên công ty đang trống".to_owned());
        }
        if self.ds.iter().any(|c| c.ma != but && same(&c.ten, ten)) {
            return Err(format!("đã có công ty tên `{}`", ten.trim()));
        }
        Ok(())
    }

    pub fn rename(&mut self, ma: &str, ten: &str) -> Result<(), String> {
        self.free_name(ten, ma)?;
        self.company(ma)?.ten = ten.trim().to_owned();
        Ok(())
    }

    /// The company `ma`, to change it.
    pub fn company(&mut self, ma: &str) -> Result<&mut Company, String> {
        (self.ds.iter_mut().find(|c| c.ma == ma))
            .ok_or_else(|| "không có công ty này trong danh sách".to_owned())
    }

    /// Another address may be another store: what the last one said of itself is forgotten.
    pub fn move_to(&mut self, ma: &str, place: Place) -> Result<(), String> {
        let c = self.company(ma)?;
        if c.tri_thuc != place {
            c.ma_kho = None;
            c.tri_thuc = place;
        }
        Ok(())
    }

    /// Takes the company off the list; its stores are not touched. The key is the caller's to delete.
    pub fn remove(&mut self, ma: &str) -> Result<Gone, String> {
        self.company(ma)?;
        self.ds.retain(|c| c.ma != ma);
        let (sources, orders) = (self.nguon.len(), self.don.len());
        self.nguon.retain(|n| n.2 != ma);
        self.don.retain(|d| d.1 != ma);
        self.nguon_cu.take_if(|m| m == ma);
        self.dang_xem.take_if(|m| m == ma);
        Ok(Gone {
            sources: sources - self.nguon.len(),
            orders: orders - self.don.len(),
        })
    }

    /// Keeps what a store said of itself (`trang-thai`). An error: another store answers there now.
    /// An old store says nothing, and that is no error.
    pub fn met(&mut self, ma: &str, status: &Value) -> Result<(), String> {
        let c = self.company(ma)?;
        if let Some(now) = status["ma_kho"].as_str().filter(|s| !s.is_empty()) {
            if c.ma_kho.as_deref().is_some_and(|old| old != now) {
                return Err(format!(
                    "Địa chỉ của {} giờ là một kho khác. Kiểm lại địa chỉ trong Cài đặt > Các kho.",
                    c.ten
                ));
            }
            c.ma_kho = Some(now.to_owned());
        }
        if let Some(nganh) = status["nganh"].as_str() {
            nganh.trim().clone_into(&mut c.nganh);
        }
        Ok(())
    }
}

/// The list on disk.
pub struct Companies {
    data_dir: PathBuf,
}

impl Companies {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
        }
    }

    /// `None`: there was never a list. A file that cannot be read is an error, never an empty list.
    pub fn read(&self) -> Result<Option<Book>, String> {
        let bytes = match fs::read(self.data_dir.join(FILE)) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{FILE}: {e}")),
        };
        let book: Book =
            serde_json::from_slice(&bytes).map_err(|e| format!("{FILE} bị hỏng: {e}"))?;
        if book.ban != VERSION {
            return Err(format!("{FILE} là của một bản AHW khác ({})", book.ban));
        }
        Ok(Some(book))
    }

    /// Reads, changes and saves under a lock. An error of `change` saves nothing.
    pub fn update<T>(
        &self,
        change: impl FnOnce(&mut Book) -> Result<T, String>,
    ) -> Result<T, String> {
        let _lock = locked(&self.data_dir.join("cong-ty.lock"))?;
        let before = self.read()?;
        let mut book = before.clone().unwrap_or_default();
        let done = change(&mut book)?;
        if before.as_ref() != Some(&book) {
            let bytes = serde_json::to_vec_pretty(&book).map_err(|e| e.to_string())?;
            write_atomic(&self.data_dir.join(FILE), &bytes).map_err(|e| format!("{FILE}: {e}"))?;
        }
        Ok(done)
    }
}

/// The key store name of a company's key.
pub fn key_name(ma: &str) -> String {
    format!("cong-ty:{ma}:khoa")
}

/// Whether a plugin with these settings is the way to a store.
pub fn is_store_plugin(decls: &[SettingDecl]) -> bool {
    [ADDRESS, KEY, CERT]
        .iter()
        .all(|k| decls.iter().any(|d| d.key == *k))
}

/// The settings of a plugin that are its own to set: the connection of a store plugin is that of a
/// company once there are companies.
pub fn own_settings(data_dir: &Path, decls: &[SettingDecl]) -> Vec<SettingDecl> {
    let moved = is_store_plugin(decls) && !matches!(Companies::new(data_dir).read(), Ok(None));
    (decls.iter())
        .filter(|d| !moved || ![ADDRESS, KEY, CERT].contains(&d.key.as_str()))
        .cloned()
        .collect()
}

/// Puts the connection of `company` in place of the plugin's own. Without a company there is none.
fn connect(
    env: &mut ProcessEnv,
    plugin: &str,
    company: Option<&Company>,
    store: Option<&dyn SecretStore>,
) -> Result<(), String> {
    let names = [ADDRESS, KEY, CERT].map(env_name);
    let old = std::mem::take(&mut env.vars);
    let (own, rest): (Vec<_>, Vec<_>) = old.into_iter().partition(|v| names.contains(&v.0));
    env.vars = rest;
    // A key that goes is no longer one to hide: it does not reach the process.
    env.secrets.retain(|s| !own.iter().any(|v| v.1 == *s));
    let Some(c) = company else {
        return Ok(());
    };
    let Place::Chu {
        plugin: through,
        dia_chi,
        chung_chi,
    } = &c.tri_thuc
    else {
        return Err(format!("{} chưa có Kho tri thức", c.ten));
    };
    if through != plugin {
        return Err(format!(
            "Kho của {} dùng plugin `{through}`, không dùng `{plugin}`",
            c.ten
        ));
    }
    env.vars.push((names[0].clone(), dia_chi.clone()));
    if !chung_chi.is_empty() {
        env.vars.push((names[2].clone(), chung_chi.clone()));
    }
    let key = match store {
        Some(s) => s.get(&key_name(&c.ma)).map_err(|e| e.to_string())?,
        None => None,
    };
    if let Some(key) = key.filter(|k| !k.is_empty()) {
        env.vars.push((names[1].clone(), key.clone()));
        env.secrets.push(key);
    }
    Ok(())
}

/// For whom a store plugin runs.
#[derive(Debug, Clone, Copy)]
pub enum For<'a> {
    /// The company on the store tabs.
    Shown,
    /// This one, or no connection at all.
    One(Option<&'a str>),
    /// The one that was named, else the only one there is.
    Named(Option<&'a str>),
}

/// The settings of the plugin in `plugin_dir` for `who`, and the company's name when it is a store
/// plugin and there are companies.
pub fn env_for(
    plugin_dir: &Path,
    decls: &[SettingDecl],
    store: Option<&dyn SecretStore>,
    who: For<'_>,
) -> Result<(ProcessEnv, Option<String>), String> {
    let mut env = plugin_settings::env_for(plugin_dir, decls, store)?;
    if !is_store_plugin(decls) {
        return Ok((env, None));
    }
    let data = plugin_dir.parent().and_then(Path::parent);
    let book = match data {
        Some(d) => Companies::new(d).read()?,
        None => None,
    };
    // Before there is a list the plugin has the connection it always had.
    let Some(book) = book else {
        return Ok((env, None));
    };
    let company = match who {
        For::Shown => book.shown(),
        For::One(None) => None,
        For::One(Some(ma)) => {
            let found = book.ds.iter().find(|c| c.ma == ma);
            Some(found.ok_or("công ty này không còn trong danh sách")?)
        }
        For::Named(which) => Some(named(&book, which)?),
    };
    let id = plugin_dir.file_name().unwrap_or_default().to_string_lossy();
    connect(&mut env, &id, company, store)?;
    Ok((env, company.map(|c| c.ten.clone())))
}

fn named<'a>(book: &'a Book, which: Option<&str>) -> Result<&'a Company, String> {
    let all = || {
        let names: Vec<_> = book.ds.iter().map(|c| c.ten.as_str()).collect();
        names.join(", ")
    };
    match (which.map(str::trim).filter(|w| !w.is_empty()), &book.ds[..]) {
        (_, []) => Err("Chưa có công ty nào. Thêm ở Cài đặt > Các kho.".to_owned()),
        (Some(w), _) => {
            (book.find(w)).ok_or_else(|| format!("Không có công ty `{w}`. Đang có: {}.", all()))
        }
        (None, [one]) => Ok(one),
        (None, _) => Err(format!(
            "Có nhiều công ty: truyền `{ARG}` là một trong: {}.",
            all()
        )),
    }
}

/// Whether `skill` may work for the company `ma`: one that carries the prefix of a company is made
/// to the standards and prices of that company only (spec item 32).
pub fn skill_fits(book: &Book, plugins: &[String], skill: &str, ma: &str) -> Result<(), String> {
    let Some((own, _)) = skill.split_once('-') else {
        return Ok(());
    };
    let c = (book.ds.iter().find(|c| c.ma == ma)).ok_or("công ty này không còn trong danh sách")?;
    let of_one = (book.ds.iter()).any(|c| c.tien_to.as_deref() == Some(own))
        || (plugins.iter()).any(|p| p.split('-').next() == Some(own));
    if of_one && c.tien_to.as_deref() != Some(own) {
        return Err(format!(
            "Skill `{skill}` viết theo quy chuẩn của công ty khác, không chạy cho đơn của {}.",
            c.ten
        ));
    }
    Ok(())
}

/// The names of the order lists the plugin has.
pub fn sources(run: &dyn crate::donai::teams::PluginRun) -> Result<Vec<String>, String> {
    crate::donai::lists::source_names(run)
}

/// Gives the order lists there were before the companies their names, once the plugin can say them.
pub fn settle_sources(
    data_dir: &Path,
    plugin: &str,
    run: &dyn crate::donai::teams::PluginRun,
) -> Result<(), String> {
    let all = Companies::new(data_dir);
    if all.read()?.is_none_or(|b| b.nguon_cu.is_none()) {
        return Ok(());
    }
    let names = sources(run)?;
    if names.is_empty() {
        return Ok(());
    }
    all.update(|b| {
        b.name_sources(plugin, &names);
        Ok(())
    })
}

/// The names of the plugin folders of `data_dir`.
pub fn plugin_ids(data_dir: &Path) -> Vec<String> {
    (fs::read_dir(data_dir.join("plugins"))
        .into_iter()
        .flatten()
        .flatten())
    .filter_map(|e| e.file_name().into_string().ok())
    .collect()
}

/// The file beside the chat of an order that says whose store the chat has read.
const PIN: &str = "cong-ty.json";

/// The company the chat of `order` was begun for.
pub fn pinned(data_dir: &Path, order: &OrderRef) -> Option<String> {
    let bytes = fs::read(order.chat_root(data_dir).join(PIN)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The company a turn of `order` runs for (spec items 30 and 31). `None`: there are no companies
/// here. An error says why the turn may not start.
pub fn for_turn(data_dir: &Path, order: &OrderRef) -> Result<Option<Company>, String> {
    let Some(book) = Companies::new(data_dir).read()? else {
        return Ok(None);
    };
    let now = (book.of_order(order))
        .ok_or("Đơn này chưa thuộc công ty nào. Chọn công ty cho đơn, hoặc cho cả danh sách đơn ở Cài đặt > Các kho.")?;
    match pinned(data_dir, order) {
        Some(ma) if ma != now.ma => Err(format!(
            "Đơn đã chuyển sang {}, mà chat này đã đọc dữ liệu của công ty trước. Mở phiên mới để làm tiếp.",
            now.ten
        )),
        Some(_) => Ok(Some(now.clone())),
        None => {
            let root = order.chat_root(data_dir);
            fs::create_dir_all(&root).map_err(|e| e.to_string())?;
            let bytes = serde_json::to_vec(&now.ma).map_err(|e| e.to_string())?;
            write_atomic(&root.join(PIN), &bytes).map_err(|e| e.to_string())?;
            Ok(Some(now.clone()))
        }
    }
}

/// The next turn of `order` begins a new chat, for the company the order has then. The old chat
/// stays on disk.
pub fn new_chat(data_dir: &Path, order: &OrderRef) -> Result<(), String> {
    crate::donai::order::leave_chat(data_dir, order)?;
    match fs::remove_file(order.chat_root(data_dir).join(PIN)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// The read tools of the store plugin of `company`, as an order session is given them.
pub fn read_tools(ctx: &Context, company: &Company) -> Vec<std::sync::Arc<tool::ToolDef>> {
    let Place::Chu { plugin, .. } = &company.tri_thuc else {
        return Vec::new();
    };
    tool::of_store(ctx, plugin)
}

/// Asks the store of `ma` how it is, and keeps what it says of itself. An error is in words for the
/// user.
pub fn check(ctx: &Context, data_dir: &Path, ma: &str) -> Result<Value, String> {
    let book = Companies::new(data_dir).read()?.unwrap_or_default();
    let c = (book.ds.iter().find(|c| c.ma == ma)).ok_or("công ty này không còn trong danh sách")?;
    let def = (read_tools(ctx, c).into_iter())
        .find(|d| d.name.ends_with("trang_thai"))
        .ok_or_else(|| format!("Plugin kho của {} chưa cài hoặc đang tắt.", c.ten))?;
    let said = tool::call_for(ctx, &def.name, &json!({}), data_dir, For::One(Some(ma)))?;
    let status = said.get("ket_qua").cloned().unwrap_or_default();
    Companies::new(data_dir).update(|b| b.met(ma, &status))?;
    Ok(status)
}

/// The keys of every company, to be hidden.
pub(crate) fn keys(data_dir: &Path, store: &dyn SecretStore) -> Vec<String> {
    let book = Companies::new(data_dir).read().ok().flatten();
    (book.into_iter().flat_map(|b| b.ds))
        .filter_map(|c| store.get(&key_name(&c.ma)).ok().flatten())
        .filter(|k| !k.is_empty())
        .collect()
}

/// Runs a store tool for the company `ma` and no other: the caller may not name one.
pub fn call_fixed(
    ctx: &Context,
    name: &str,
    args: &Value,
    ma: &str,
    workspace: &Path,
) -> Result<Value, String> {
    if args.get(ARG).is_some() {
        return Err(format!(
            "Phiên này chỉ tra kho của công ty của đơn: bỏ `{ARG}`."
        ));
    }
    tool::call_for(ctx, name, args, workspace, For::One(Some(ma)))
}

/// The result of a store tool with the name of the company it is from.
pub(crate) fn signed(company: Option<String>, result: Value) -> Value {
    match company {
        Some(ten) => json!({ "cong_ty": ten, "ket_qua": result }),
        None => result,
    }
}

/// Makes the first company of the connection a store plugin had before there were companies (spec
/// items 19 to 22). The key is kept and read back before the list is written, and only then taken
/// out of the settings file. `ten` names it when the id of the plugin does not say whose it is. Run at every start: it ends a move that was cut short. `true`: made now.
pub fn adopt(
    manager: &PluginManager,
    data_dir: &Path,
    store: &dyn SecretStore,
    ten: &str,
) -> Result<bool, String> {
    let all = Companies::new(data_dir);
    let mut made = false;
    for info in manager.infos() {
        if !is_store_plugin(&info.settings) {
            continue;
        }
        let dir = manager.plugin_dir(&info.id);
        let old = |key: &str| {
            let v = plugin_settings::load_plain(&dir, key)?;
            v.as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let kept = secret_name(&info.id, KEY);
        let key = match old(KEY) {
            Some(k) => Some(k),
            None => store.get(&kept).map_err(|e| e.to_string())?,
        };
        let book = all.read()?;
        if book.is_none() {
            let (Some(dia_chi), Some(key)) = (old(ADDRESS), &key) else {
                continue;
            };
            let mut company = Company::new(
                ten,
                Place::Chu {
                    plugin: info.id.clone(),
                    dia_chi,
                    chung_chi: old(CERT).unwrap_or_default(),
                },
            );
            // `abc-kho` is the store plugin of the company ABC, whose skills are `abc-…`.
            if let Some((own, _)) = info.id.split_once('-') {
                company.tien_to = Some(own.to_owned());
                company.ten = own.to_uppercase();
            }
            let name = key_name(&company.ma);
            store.set(&name, key).map_err(|e| e.to_string())?;
            if store.get(&name).map_err(|e| e.to_string())?.as_ref() != Some(key) {
                return Err("kho khóa không giữ được khóa truy cập".to_owned());
            }
            all.update(|b| {
                b.nguon_cu = Some(company.ma.clone());
                b.add(company)
            })?;
            made = true;
        } else if let Some(key) = &key {
            // Only a key that a company has is wiped here.
            let has = keys(data_dir, store).contains(key);
            if !has {
                continue;
            }
        }
        plugin_settings::forget(&dir, KEY)?;
        store.delete(&kept).map_err(|e| e.to_string())?;
    }
    Ok(made)
}
