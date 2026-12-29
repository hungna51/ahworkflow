//! Cài đặt > Các kho (G30): the companies, where the stores of each are, and which order lists are
//! whose. What a control changes goes through [`apply`], on the same list the assistant changes.

use std::path::Path;
use std::sync::Arc;

use ahw_core::actions::{self, Action, Actor};
use ahw_core::cong_ty::{self, Book, Companies, Company, Place};
use ahw_core::context::Context;
use ahw_core::plugins::PluginManager;
use ahw_core::secrets::{self, SecretStore};
use dioxus::prelude::*;

use crate::plugins_page::Rev;
use crate::strings::t;

const BTN: &str = "rounded-md border border-[var(--border-c)] px-3 py-1 text-[13px] hover:bg-[var(--hover-bg)] disabled:opacity-50";
const DANGER: &str = "self-start rounded-md border border-[var(--border-c)] px-3 py-1 text-[13px] text-[var(--err)] hover:bg-[var(--hover-bg)]";
const BOX: &str = "w-full min-w-0 rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2 py-1.5 text-[13px]";
const NOTE: &str = "text-xs text-[var(--text-muted)]";

/// What a control of the page does.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Add {
        plugin: String,
    },
    Rename(String, String),
    /// Company, address, certificate.
    Move(String, String, String),
    Key(String, String),
    Remove(String),
    /// Plugin, order list, company; `None`: nobody's.
    Source(String, String, Option<String>),
}

/// Makes the change. The words of an error are for the user and hold no key.
pub fn apply(data_dir: &Path, store: &dyn SecretStore, change: &Change) -> Result<(), String> {
    let all = Companies::new(data_dir);
    match change {
        Change::Add { plugin } => all.update(|b| {
            // The first free name: two companies never share one.
            let base = t("companies.new");
            let ten = (1..)
                .map(|n| {
                    if n == 1 {
                        base.to_owned()
                    } else {
                        format!("{base} {n}")
                    }
                })
                .find(|ten| b.find(ten).is_none())
                .expect("names do not run out");
            b.add(Company::new(
                &ten,
                Place::Chu {
                    plugin: plugin.clone(),
                    dia_chi: String::new(),
                    chung_chi: String::new(),
                },
            ))
        }),
        Change::Rename(ma, ten) => all.update(|b| b.rename(ma, ten)),
        Change::Move(ma, dia_chi, chung_chi) => {
            let (dia_chi, chung_chi) = (dia_chi.trim(), chung_chi.trim());
            if !dia_chi.starts_with("https://") {
                return Err(t("companies.need_https").to_owned());
            }
            all.update(|b| {
                let Place::Chu { plugin, .. } = b.company(ma)?.tri_thuc.clone() else {
                    return Err(t("companies.no_server").to_owned());
                };
                b.move_to(
                    ma,
                    Place::Chu {
                        plugin,
                        dia_chi: dia_chi.to_owned(),
                        chung_chi: chung_chi.to_owned(),
                    },
                )
            })
        }
        Change::Key(ma, key) => {
            let key = key.trim();
            if key.is_empty() {
                return Err(t("companies.need_key").to_owned());
            }
            all.read()?.unwrap_or_default().company(ma)?;
            store
                .set(&cong_ty::key_name(ma), key)
                .map_err(|e| e.to_string())
        }
        Change::Remove(ma) => {
            all.update(|b| b.remove(ma))?;
            (store.delete(&cong_ty::key_name(ma)))
                .map(drop)
                .map_err(|e| e.to_string())
        }
        Change::Source(plugin, source, ma) => {
            all.update(|b| b.set_source(plugin, source, ma.as_deref()))
        }
    }
}

/// The words of the change for the log of actions.
fn words(change: &Change) -> (&'static str, String) {
    match change {
        Change::Add { plugin } => ("thêm công ty", plugin.clone()),
        Change::Rename(ma, _) => ("đổi tên công ty", ma.clone()),
        Change::Move(ma, ..) => ("đổi địa chỉ kho", ma.clone()),
        Change::Key(ma, _) => ("đặt khóa kho của công ty", ma.clone()),
        Change::Remove(ma) => ("bỏ công ty", ma.clone()),
        Change::Source(_, source, _) => ("đặt công ty cho danh sách đơn", source.clone()),
    }
}

/// What the page is drawn from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    pub book: Book,
    /// The ids of the companies that have a key here.
    pub keyed: Vec<String>,
    /// Store plugins that are installed: id and name.
    pub plugins: Vec<(String, String)>,
    /// The plugin with orders, and its lists.
    pub lists: Option<(String, Vec<String>)>,
    /// What the last check of a store said, by company: whether it is good, and the words.
    pub checked: Vec<(String, bool, String)>,
    pub asking: Option<String>,
    pub error: Option<String>,
}

/// What the page asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Do(Change),
    Check(String),
}

#[component]
fn Field(
    id: String,
    label: &'static str,
    #[props(default)] note: &'static str,
    value: String,
    #[props(default)] secret: bool,
    #[props(default)] holder: String,
    on_done: EventHandler<String>,
) -> Element {
    let mut typed = use_signal(|| value.clone());
    // Another hand changed it: what is shown is what is kept.
    use_effect(use_reactive!(|value| typed.set(value)));
    let before = value.clone();
    rsx! {
        div { class: "flex flex-col gap-1",
            label { r#for: "{id}", class: "text-[13px]", {label} }
            input {
                id: "{id}",
                class: BOX,
                r#type: if secret { "password" } else { "text" },
                autocomplete: "off",
                placeholder: "{holder}",
                value: "{typed}",
                oninput: move |e| typed.set(e.value()),
                onchange: move |e| {
                    let now = e.value();
                    if now != before {
                        on_done.call(now);
                    }
                    if secret {
                        typed.set(String::new());
                    }
                },
            }
            if !note.is_empty() {
                p { class: NOTE, {note} }
            }
        }
    }
}

#[component]
fn CompanyPart(c: Company, view: View, on: EventHandler<Act>) -> Element {
    let mut leaving = use_signal(|| false);
    let ma = c.ma.clone();
    let (plugin, dia_chi, chung_chi) = match &c.tri_thuc {
        Place::Chu {
            plugin,
            dia_chi,
            chung_chi,
        } => (plugin.clone(), dia_chi.clone(), chung_chi.clone()),
        Place::Cung => Default::default(),
    };
    let keyed = view.keyed.contains(&ma);
    let installed = view.plugins.iter().any(|p| p.0 == plugin);
    let checked = view.checked.iter().find(|x| x.0 == ma).cloned();
    let asking = view.asking.as_deref() == Some(&ma);
    let trade = if c.nganh.is_empty() {
        t("companies.no_trade").to_owned()
    } else {
        c.nganh.clone()
    };
    let gone = {
        let mut book = view.book.clone();
        book.remove(&ma).ok()
    };
    let id = |part: &str| format!("cty-{ma}-{part}");
    let (m1, m2, m3, m4, m5, m6) = (
        ma.clone(),
        ma.clone(),
        ma.clone(),
        ma.clone(),
        ma.clone(),
        ma.clone(),
    );
    let (at, cert) = (dia_chi.clone(), chung_chi.clone());
    rsx! {
        section { class: "flex flex-col gap-3 rounded-lg border border-[var(--border-c)] p-4", "data-role": "cong-ty-muc",
            div {
                h3 { class: "break-words text-sm font-semibold", "{c.ten}" }
                p { class: NOTE, {trade} }
            }
            Field {
                id: id("ten"),
                label: t("companies.name"),
                note: t("companies.name_note"),
                value: c.ten.clone(),
                on_done: move |ten| on.call(Act::Do(Change::Rename(m1.clone(), ten))),
            }
            h4 { class: "mt-1 text-[13px] font-semibold", {t("nav.knowledge")} }
            if !installed {
                p { class: "text-[13px] text-[var(--err)]", role: "alert", {t("companies.no_plugin").replace("{plugin}", &plugin)} }
            }
            Field {
                id: id("dia-chi"),
                label: t("companies.address"),
                value: dia_chi,
                holder: "https://192.168.1.10:8443",
                on_done: move |now| on.call(Act::Do(Change::Move(m2.clone(), now, cert.clone()))),
            }
            Field {
                id: id("khoa"),
                label: t("companies.key"),
                note: t("companies.key_note"),
                value: "",
                secret: true,
                holder: if keyed { t("companies.has_key") } else { t("companies.no_key") },
                on_done: move |key| on.call(Act::Do(Change::Key(m3.clone(), key))),
            }
            Field {
                id: id("chung-chi"),
                label: t("companies.cert"),
                note: t("companies.cert_note"),
                value: chung_chi,
                on_done: move |now| on.call(Act::Do(Change::Move(m4.clone(), at.clone(), now))),
            }
            div { class: "flex flex-wrap items-center gap-3",
                button {
                    class: BTN,
                    r#type: "button",
                    disabled: asking,
                    onclick: move |_| on.call(Act::Check(m5.clone())),
                    {t("companies.check")}
                }
                span { role: "status", class: "min-w-0 break-words text-[13px]",
                    if asking {
                        {t("company.asking")}
                    } else if let Some((_, good, said)) = checked {
                        span { class: if good { "text-[var(--ok)]" } else { "text-[var(--err)]" }, {said} }
                    }
                }
            }
            h4 { class: "mt-1 text-[13px] font-semibold", {t("nav.data")} }
            p { class: "text-[13px]", {t("companies.same_place")} }
            if leaving() {
                div { class: "flex flex-col gap-2 rounded-md border border-[var(--err)] p-3 text-[13px]", role: "alertdialog", "aria-label": t("companies.remove"),
                    p {
                        {t("companies.remove_sure").replace("{ten}", &c.ten)
                            .replace("{ds}", &gone.map_or(0, |g| g.sources).to_string())
                            .replace("{don}", &gone.map_or(0, |g| g.orders).to_string())}
                    }
                    div { class: "flex gap-2",
                        button { class: BTN, r#type: "button", onclick: move |_| leaving.set(false), {t("companies.stay")} }
                        button {
                            class: DANGER,
                            r#type: "button",
                            "data-role": "cong-ty-bo",
                            onclick: move |_| on.call(Act::Do(Change::Remove(m6.clone()))),
                            {t("companies.remove")}
                        }
                    }
                }
            } else {
                button { class: DANGER, r#type: "button", onclick: move |_| leaving.set(true), {t("companies.remove")} }
            }
        }
    }
}

/// The page as it is drawn.
#[component]
pub fn CompaniesForm(view: View, on: EventHandler<Act>) -> Element {
    let first = view.plugins.first().map(|p| p.0.clone());
    let of = |plugin: &str, source: &str| {
        (view.book.nguon.iter())
            .find(|n| n.0 == plugin && n.1 == source)
            .map(|n| n.2.clone())
            .or_else(|| view.book.nguon_cu.clone())
            .unwrap_or_default()
    };
    rsx! {
        div { class: "flex max-w-3xl flex-col gap-4", "data-role": "cac-kho",
            div { class: "flex flex-wrap items-center justify-between gap-3",
                p { class: "min-w-0 flex-1 text-[13px] text-[var(--text-muted)]", {t("companies.about")} }
                button {
                    class: BTN,
                    r#type: "button",
                    disabled: first.is_none(),
                    onclick: {
                        let first = first.clone();
                        move |_| {
                            if let Some(plugin) = first.clone() {
                                on.call(Act::Do(Change::Add { plugin }));
                            }
                        }
                    },
                    {t("companies.add")}
                }
            }
            if first.is_none() {
                p { class: "text-[13px]", {t("companies.need_plugin")} }
            }
            if let Some(why) = &view.error {
                p { class: "break-words text-[13px] text-[var(--err)]", role: "alert", "{why}" }
            }
            for c in view.book.ds.clone() {
                CompanyPart { key: "{c.ma}", c: c.clone(), view: view.clone(), on }
            }
            if let Some((plugin, lists)) = &view.lists {
                if !lists.is_empty() && !view.book.ds.is_empty() {
                    section { class: "flex flex-col gap-2 rounded-lg border border-[var(--border-c)] p-4",
                        h3 { class: "text-sm font-semibold", {t("companies.lists")} }
                        p { class: NOTE, {t("companies.lists_note")} }
                        for (i , source) in lists.iter().cloned().enumerate() {
                            div { key: "{source}", class: "flex flex-wrap items-center justify-between gap-2 text-[13px]",
                                label { r#for: "cty-nguon-{i}", class: "min-w-0 break-words", "{source}" }
                                select {
                                    id: "cty-nguon-{i}",
                                    class: "min-w-0 max-w-full rounded-md border border-[var(--border-c)] bg-[var(--surface)] px-2 py-1",
                                    value: of(plugin, &source),
                                    onchange: {
                                        let (plugin, source) = (plugin.clone(), source.clone());
                                        move |e: FormEvent| {
                                            let ma = Some(e.value()).filter(|m| !m.is_empty());
                                            on.call(Act::Do(Change::Source(plugin.clone(), source.clone(), ma)));
                                        }
                                    },
                                    option { value: "", selected: of(plugin, &source).is_empty(), {t("companies.nobody")} }
                                    for c in view.book.ds.iter() {
                                        option { key: "{c.ma}", value: "{c.ma}", selected: of(plugin, &source) == c.ma, "{c.ten}" }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The page without what is asked over the network.
fn load(ctx: &Context, manager: &PluginManager) -> View {
    let (book, error) = match Companies::new(&crate::data_dir()).read() {
        Ok(book) => (book.unwrap_or_default(), None),
        Err(e) => (Book::default(), Some(e)),
    };
    let store = secrets::store(ctx);
    let has = |c: &&Company| {
        (store.as_ref())
            .is_some_and(|s| s.get(&cong_ty::key_name(&c.ma)).is_ok_and(|k| k.is_some()))
    };
    let keyed = book.ds.iter().filter(has).map(|c| c.ma.clone()).collect();
    let plugins = (manager.infos().into_iter())
        .filter(|i| cong_ty::is_store_plugin(&i.settings))
        .map(|i| (i.id, i.title))
        .collect();
    View {
        book,
        keyed,
        plugins,
        error,
        ..View::default()
    }
}

/// The page: reads the list again after each change, also one of the assistant.
#[component]
pub fn CompaniesPage() -> Element {
    let ctx = use_context::<Context>();
    let manager = use_context::<Arc<PluginManager>>();
    let rev = try_use_context::<Rev>();
    let _ = rev.map(|r| (r.0)());
    let mut own = use_signal(|| 0u32);
    own();
    let mut error = use_signal(|| None::<String>);
    let mut asking = use_signal(|| None::<String>);
    let mut checked = use_signal(Vec::<(String, bool, String)>::new);
    let mut lists = use_signal(|| None::<(String, Vec<String>)>);
    use_future({
        let manager = manager.clone();
        move || {
            let manager = manager.clone();
            async move {
                let got = tokio::task::spawn_blocking(move || {
                    let (id, run) = crate::order_ai::teams_plugin(&manager)?;
                    Some((id, cong_ty::sources(&*run)))
                })
                .await;
                match got {
                    Ok(Some((id, Ok(names)))) => lists.set(Some((id, names))),
                    Ok(Some((_, Err(why)))) => error.set(Some(why)),
                    _ => {}
                }
            }
        }
    });
    let kept = load(&ctx, &manager);
    let view = View {
        lists: lists(),
        checked: checked(),
        asking: asking(),
        error: kept.error.clone().or_else(&*error),
        ..kept
    };
    let on = move |act: Act| match act {
        Act::Do(change) => {
            let done = match secrets::store(&ctx) {
                Some(store) => apply(&crate::data_dir(), &*store, &change),
                None => Err(t("companies.no_store").to_owned()),
            };
            let (what, target) = words(&change);
            let mut action = Action::now(Actor::User, "company", &target, what);
            action.ok = done.is_ok();
            actions::note(&ctx, &action);
            if done.is_ok()
                && let Change::Move(ma, ..) | Change::Key(ma, _) = &change
            {
                checked.write().retain(|c| c.0 != *ma);
            }
            error.set(done.err());
            *own.write() += 1;
            if let Some(Rev(mut rev)) = rev {
                *rev.write() += 1;
            }
        }
        Act::Check(ma) => {
            let ctx = ctx.clone();
            asking.set(Some(ma.clone()));
            spawn(async move {
                let who = ma.clone();
                let got = tokio::task::spawn_blocking(move || {
                    cong_ty::check(&ctx, &crate::data_dir(), &who)
                })
                .await;
                let (good, said) = match got.map_err(|e| e.to_string()).and_then(|r| r) {
                    Ok(_) => (true, t("company.good").to_owned()),
                    Err(why) => (false, why),
                };
                checked.write().retain(|c| c.0 != ma);
                checked.write().push((ma, good, said));
                asking.set(None);
                *own.write() += 1;
            });
        }
    };
    rsx! { CompaniesForm { view, on } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use ahw_core::secrets::MemStore;

    fn place() -> String {
        "ohta-kho".into()
    }

    #[test]
    fn g30_50_every_control_changes_the_list_the_app_reads() {
        let dir = tempfile::tempdir().unwrap();
        let keys = MemStore::default();
        let run = |c: Change| apply(dir.path(), &keys, &c);
        let book = || Companies::new(dir.path()).read().unwrap().unwrap();
        run(Change::Add { plugin: place() }).unwrap();
        run(Change::Add { plugin: place() }).unwrap();
        let (a, b) = (book().ds[0].clone(), book().ds[1].clone());
        assert_ne!(a.ten, b.ten);
        run(Change::Rename(a.ma.clone(), "Công ty A".into())).unwrap();
        assert!(run(Change::Rename(b.ma.clone(), "công ty a".into())).is_err());
        assert!(run(Change::Move(a.ma.clone(), "http://a".into(), String::new())).is_err());
        run(Change::Move(
            a.ma.clone(),
            " https://a:1 ".into(),
            "a.crt".into(),
        ))
        .unwrap();
        run(Change::Key(a.ma.clone(), " ohk_a ".into())).unwrap();
        assert!(run(Change::Key(a.ma.clone(), " ".into())).is_err());
        assert!(run(Change::Key("khong-co".into(), "ohk_x".into())).is_err());
        assert_eq!(
            keys.get(&cong_ty::key_name(&a.ma)).unwrap().as_deref(),
            Some("ohk_a")
        );
        run(Change::Source(
            "teams".into(),
            "Đơn A".into(),
            Some(a.ma.clone()),
        ))
        .unwrap();
        assert_eq!(book().nguon.len(), 1);
        run(Change::Remove(a.ma.clone())).unwrap();
        assert_eq!(keys.get(&cong_ty::key_name(&a.ma)).unwrap(), None);
        assert_eq!((book().ds.len(), book().nguon.len()), (1, 0));
    }

    #[test]
    fn g30_51_the_page_never_draws_a_key_and_names_every_control() {
        fn app() -> Element {
            let mut book = Book::default();
            let mut c = Company::new(
                "Công ty A",
                Place::Chu {
                    plugin: "ohta-kho".into(),
                    dia_chi: "https://a:1".into(),
                    chung_chi: String::new(),
                },
            );
            c.ma = "a1".into();
            book.add(c).unwrap();
            let view = View {
                keyed: vec!["a1".into()],
                lists: Some(("teams".into(), vec!["Đơn hàng".into()])),
                checked: vec![("a1".into(), false, "Không tới được máy chủ".into())],
                book,
                ..View::default()
            };
            rsx! { CompaniesForm { view, on: |_| {} } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        for words in [
            t("companies.has_key"),
            "Không tới được máy chủ",
            "Đơn hàng",
            t("companies.need_plugin"),
            "ohta-kho",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        assert!(!h.contains("ohk_"));
    }
}
