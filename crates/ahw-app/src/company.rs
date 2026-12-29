//! Whose stores the two store tabs show (G30): the line above them with the company, its trade and
//! how its store is, and who changes things there.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ahw_core::cong_ty::{self, Book, Companies, Company, Place};
use ahw_core::context::Context;
use ahw_core::plugins::PluginManager;
use dioxus::prelude::*;
use serde_json::json;

use crate::plugins_page::Rev;
use crate::strings::t;

/// A store that answered this short a time ago is not asked again before its tab is drawn.
const FRESH: Duration = Duration::from_secs(60);

/// When the store of a company last answered, and where it was then.
static ANSWERED: Mutex<Option<HashMap<String, (Place, Instant)>>> = Mutex::new(None);

fn answered(c: &Company) -> bool {
    let all = ANSWERED.lock().unwrap_or_else(PoisonError::into_inner);
    (all.as_ref().and_then(|m| m.get(&c.ma)))
        .is_some_and(|(at, when)| *at == c.tri_thuc && when.elapsed() < FRESH)
}

fn note(c: &Company, good: bool) {
    let mut all = ANSWERED.lock().unwrap_or_else(PoisonError::into_inner);
    let all = all.get_or_insert_default();
    if good {
        all.insert(c.ma.clone(), (c.tri_thuc.clone(), Instant::now()));
    } else {
        all.remove(&c.ma);
    }
}

/// The companies, `None` when the app has none and the store plugin has its own connection.
pub fn book(data_dir: &Path) -> Result<Option<Book>, String> {
    Companies::new(data_dir).read()
}

/// The store plugin of the company on the tabs, else the first one that is installed.
pub fn store_plugin(manager: &PluginManager, book: Option<&Book>) -> Option<String> {
    let of_company = book.and_then(Book::shown).and_then(|c| match &c.tri_thuc {
        Place::Chu { plugin, .. } => Some(plugin.clone()),
        Place::Cung => None,
    });
    of_company.or_else(|| {
        (manager.infos().into_iter())
            .find(|i| cong_ty::is_store_plugin(&i.settings))
            .map(|i| i.id)
    })
}

/// Makes the first company of the connection there was (spec items 19 to 22), before any plugin
/// runs. The names of its order lists come later: the plugin may need the network for them.
pub fn begin(ctx: &Context, manager: &Arc<PluginManager>, data_dir: &Path) {
    let Some(store) = ahw_core::secrets::store(ctx) else {
        return;
    };
    if let Err(e) = cong_ty::adopt(manager, data_dir, &*store, t("companies.first")) {
        eprintln!("cong-ty.json: {e}");
        return;
    }
    let (manager, data_dir) = (Arc::clone(manager), data_dir.to_owned());
    std::thread::spawn(move || {
        if let Some((id, run)) = crate::order_ai::teams_plugin(&manager)
            && let Err(e) = cong_ty::settle_sources(&data_dir, &id, &*run)
        {
            eprintln!("cong-ty.json: {e}");
        }
    });
}

/// How the store of the company on screen is.
#[derive(Debug, Clone, PartialEq)]
pub enum Health {
    Asking,
    Good,
    /// Why nothing of it is shown.
    Bad(String),
}

/// Asks the store before anything of it is drawn: behind the address may be another store now.
pub fn use_health(company: Option<Company>, again: u32) -> Health {
    let ctx = try_use_context::<Context>();
    let mut said = use_signal(|| None::<(String, Health)>);
    let now = company.clone();
    use_effect(use_reactive!(|(company, again)| {
        let _ = again;
        let (Some(c), Some(ctx)) = (company, ctx.clone()) else {
            return;
        };
        if answered(&c) {
            said.set(Some((c.ma.clone(), Health::Good)));
            return;
        }
        said.set(Some((c.ma.clone(), Health::Asking)));
        spawn(async move {
            let ma = c.ma.clone();
            let asked = tokio::task::spawn_blocking(move || {
                let done = cong_ty::check(&ctx, &crate::data_dir(), &c.ma);
                note(&c, done.is_ok());
                done
            })
            .await;
            // An answer about a company that is no longer on screen says nothing.
            if said.peek().as_ref().is_none_or(|s| s.0 != ma) {
                return;
            }
            let health = match asked.map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(_) => Health::Good,
                Err(why) => Health::Bad(why),
            };
            said.set(Some((ma, health)));
        });
    }));
    match (now, said()) {
        (None, _) => Health::Good,
        (Some(c), Some((ma, health))) if ma == c.ma => health,
        _ => Health::Asking,
    }
}

/// The company of the store tabs: its name, or the choice when there are several.
#[component]
pub fn CompanyBar(shown: Company, all: Vec<(String, String)>, health: Health) -> Element {
    let rev = try_use_context::<Rev>();
    let ways = try_use_context::<crate::plugin_dl::Ways>();
    let mut wrong = use_signal(|| None::<String>);
    let (words, colour) = match &health {
        Health::Asking => (t("company.asking"), "text-[var(--text-muted)]"),
        Health::Good => (t("company.good"), "text-[var(--ok)]"),
        Health::Bad(_) => (t("company.bad"), "text-[var(--err)]"),
    };
    let mut choose = move |ma: String| {
        let done = Companies::new(&crate::data_dir()).update(|b| {
            b.company(&ma)?;
            b.dang_xem = Some(ma.clone());
            Ok(())
        });
        wrong.set(done.err());
        if let Some(Rev(mut rev)) = rev {
            *rev.write() += 1;
        }
    };
    rsx! {
        div {
            class: "flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-[var(--border-c)] px-3 py-2 text-[13px]",
            "data-role": "cong-ty",
            if all.len() > 1 {
                label { r#for: "cong-ty-chon", class: "text-[var(--text-muted)]", {t("company.label")} }
                select {
                    id: "cong-ty-chon",
                    class: "min-w-0 max-w-full rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1 font-semibold",
                    value: "{shown.ma}",
                    onchange: move |e| choose(e.value()),
                    for (ma , ten) in all.iter() {
                        option { key: "{ma}", value: "{ma}", selected: *ma == shown.ma, "{ten}" }
                    }
                }
            } else {
                span { class: "min-w-0 break-words font-semibold", "{shown.ten}" }
            }
            if !shown.nganh.is_empty() {
                span { class: "text-[var(--text-muted)]", "{shown.nganh}" }
            }
            span { class: colour, role: "status", {words} }
            if let (Health::Bad(_), Some(ways)) = (&health, ways) {
                button {
                    class: "rounded-md border border-[var(--border-c)] px-2 py-0.5 hover:bg-[var(--hover-bg)]",
                    r#type: "button",
                    onclick: move |_| ways.settings.call(()),
                    {t("company.open_page")}
                }
            }
            if let Some(why) = wrong() {
                span { class: "text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

/// A store tab while no company has a store (spec item 28).
#[component]
pub fn NoCompany(title: String) -> Element {
    let ways = try_use_context::<crate::plugin_dl::Ways>();
    rsx! {
        div { class: "flex flex-col items-start gap-3 p-4 text-[13px]", "data-role": "cong-ty-chua-co",
            h2 { class: "text-base font-semibold", {title} }
            p { class: "text-[var(--text-muted)]", {t("company.none")} }
            if let Some(ways) = ways {
                button {
                    class: "rounded-md border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 py-1 font-semibold text-[var(--accent-fg)]",
                    r#type: "button",
                    onclick: move |_| ways.settings.call(()),
                    {t("company.open_page")}
                }
            }
        }
    }
}

/// Who a change of a store is written down with (spec items 34 and 35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    Named(String),
    /// Teams is there and nobody is signed in to it: the stores are only to be read.
    SignedOut,
}

/// The main account of Teams; without a plugin with orders, the Windows account.
pub fn who(manager: &PluginManager) -> Who {
    let Some((_, run)) = crate::order_ai::teams_plugin(manager) else {
        let name = std::env::var("USERNAME").unwrap_or_default();
        return if name.is_empty() {
            Who::SignedOut
        } else {
            Who::Named(name)
        };
    };
    let ran = run.run(
        &["tab", "nhan-viec", "tai-khoan"],
        &json!({}),
        Duration::from_secs(20),
    );
    let said = (ran.ok().filter(|r| r.code == Some(0)))
        .and_then(|r| serde_json::from_str::<serde_json::Value>(&r.stdout).ok());
    let name = said.and_then(|v| Some(v["chu"]["ten"].as_str()?.trim().to_owned()));
    match name {
        Some(name) if !name.is_empty() => Who::Named(name),
        _ => Who::SignedOut,
    }
}

#[cfg(test)]
thread_local! {
    /// Who a test without plugins finds signed in when the account is read.
    pub static SIGNED_IN: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// Reads [`who`] into `person`, which stays empty while nobody is signed in.
pub fn use_person(mut person: Signal<String>, again: Signal<u32>) {
    let manager = try_use_context::<Arc<PluginManager>>();
    use_effect(move || {
        let _ = again();
        let Some(manager) = manager.clone() else {
            #[cfg(test)]
            person.set(SIGNED_IN.with_borrow(Clone::clone));
            return;
        };
        spawn(async move {
            let now = tokio::task::spawn_blocking(move || who(&manager)).await;
            let name = match now {
                Ok(Who::Named(name)) => name,
                _ => String::new(),
            };
            if *person.peek() != name {
                person.set(name);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn company(ten: &str, at: &str) -> Company {
        Company::new(
            ten,
            Place::Chu {
                plugin: "kho".into(),
                dia_chi: at.into(),
                chung_chi: String::new(),
            },
        )
    }

    fn bar(shown: Company, all: Vec<(String, String)>, health: Health) -> String {
        let mut dom =
            VirtualDom::new_with_props(CompanyBar, CompanyBarProps { shown, all, health });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn g30_40_one_company_is_a_name_and_two_are_a_choice() {
        let (a, b) = (
            company("Công ty A", "https://a"),
            company("Công ty B", "https://b"),
        );
        let names = |all: &[&Company]| all.iter().map(|c| (c.ma.clone(), c.ten.clone())).collect();
        let one = bar(a.clone(), names(&[&a]), Health::Good);
        assert!(
            one.contains("Công ty A") && !one.contains("<select"),
            "{one}"
        );
        let two = bar(b.clone(), names(&[&a, &b]), Health::Bad("x".into()));
        assert!(
            two.contains("<select") && two.contains("Công ty A"),
            "{two}"
        );
        assert!(two.contains(t("company.bad")), "{two}");
    }

    #[test]
    fn g30_41_a_store_is_asked_again_once_its_address_changed() {
        let mut c = company("Công ty A", "https://a");
        assert!(!answered(&c));
        note(&c, true);
        assert!(answered(&c));
        c.tri_thuc = Place::Chu {
            plugin: "kho".into(),
            dia_chi: "https://khac".into(),
            chung_chi: String::new(),
        };
        assert!(!answered(&c));
        note(&c, true);
        note(&c, false);
        assert!(!answered(&c));
    }
}
