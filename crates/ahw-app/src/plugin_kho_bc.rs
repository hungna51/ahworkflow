//! G18j articles 2c and 3.9 on the screen: who is at this machine, the evidence asked for with a
//! change, the old and new values before it is written, and who did what in the history.

use ahw_core::plugin_kho_bc::{Fault, evidence, needs, signed};
use ahw_core::plugin_kho_du::{Diff, Opens, ProofLine, Row, Trace, text};
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_kho::{Act, BTN, Choice, Field, LABEL, MAIN, NOTE, SMALL, Wrong, focus, say};
use crate::plugin_kho_bang::Changes;
use crate::plugin_kho_don::open_file;
use crate::plugin_kho_ho_so::Go;
use crate::plugin_kho_muc::{Place, Sec, Spot};
use crate::strings::t;

/// The names the store knows.
pub(crate) const PEOPLE: &str = "kho-ds-nguoi";

/// What the parts of the screen share: the person who writes, and the message a link leads to.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Desk {
    /// The store keeps evidence and who did a change.
    pub on: Signal<bool>,
    /// The person at this machine; empty until they said so.
    pub person: Signal<String>,
    /// A change that waits for the name.
    pub held: Signal<Option<Held>>,
    /// The person changes the name.
    pub asking: Signal<bool>,
    /// The order and the place of the message in its chat.
    pub message: Signal<Option<(String, i64)>>,
    /// A person was led to a record that may still be on its way: its heading takes the focus.
    pub aim: Signal<bool>,
    /// The file of a skill a link leads to, for the record that opens next.
    pub page: Signal<Option<String>>,
    /// The last refusal and the boxes the store says it is about.
    pub refusal: Signal<(String, Vec<String>)>,
}

#[derive(Clone, PartialEq)]
pub(crate) struct Held {
    pub act: Act,
    pub send: Callback<Act>,
}

impl Desk {
    pub fn new(person: String) -> Desk {
        Desk {
            on: Signal::new(false),
            person: Signal::new(person),
            held: Signal::new(None),
            asking: Signal::new(false),
            message: Signal::new(None),
            aim: Signal::new(false),
            page: Signal::new(None),
            refusal: Signal::new(Default::default()),
        }
    }

    /// The boxes this refusal is about; none for one that is no longer the last.
    pub fn boxes(self, why: &str) -> Vec<String> {
        let last = self.refusal.read();
        if last.0 == why {
            last.1.clone()
        } else {
            vec![]
        }
    }

    /// Sends a change with the person's name in it; without a name it waits until they gave one.
    pub fn send(mut self, act: Act, send: Callback<Act>) {
        if !*self.on.peek() {
            return send.call(act);
        }
        let name = self.person.peek().trim().to_owned();
        if name.is_empty() {
            self.held.set(Some(Held { act, send }));
            self.asking.set(true);
            return;
        }
        let (tool, args, then) = act;
        send.call((tool, signed(tool, args, &name), then));
    }
}

/// Asks who is at this machine. `keep` remembers the name.
#[component]
pub(crate) fn WhoBox(desk: Desk, keep: Callback<String>) -> Element {
    let mut desk = desk;
    let name = use_signal(|| desk.person.peek().clone());
    let wrong: Signal<Wrong> = use_signal(|| None);
    let done = use_callback(move |()| {
        desk.asking.set(false);
        focus("#kho-ben-ten, #kho-khung");
    });
    let no = use_callback(move |()| {
        desk.held.set(None);
        done.call(());
    });
    let yes = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return say(wrong, "kho-ten-toi", t("kho.who_need"));
        }
        keep.call(typed.clone());
        desk.person.set(typed);
        done.call(());
        if let Some(h) = desk.held.take() {
            desk.send(h.act, h.send);
        }
    });
    let waits = desk.held.read().is_some();
    rsx! {
        div { class: "fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-3",
            div {
                class: "flex w-96 max-w-full flex-col gap-3 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] p-4 text-[13px]",
                role: "dialog",
                "aria-modal": "true",
                "aria-labelledby": "kho-ai-ten",
                "data-role": "kho-ai",
                onmounted: move |_| focus("#kho-ten-toi"),
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Escape {
                        e.stop_propagation();
                        no.call(());
                    }
                },
                h2 { id: "kho-ai-ten", class: "text-sm font-semibold", {t("kho.who_title")} }
                p { class: NOTE, {t("kho.who_why")} }
                Field { id: "kho-ten-toi", label: t("kho.who_name"), value: name, wrong, list: PEOPLE, on_enter: yes }
                div { class: "flex justify-end gap-2",
                    button { class: BTN, r#type: "button", onclick: move |_| no.call(()), {t("kho.cancel")} }
                    button { class: MAIN, r#type: "button", "data-role": "kho-ai-ghi", onclick: move |_| yes.call(()), {t(if waits { "kho.who_send" } else { "kho.who_keep" })} }
                }
            }
        }
    }
}

/// The boxes of evidence: key, label, hint.
const BOXES: [(&str, &str, &str); 12] = [
    ("don", "kho.bc_don", "kho.bc_don_hint"),
    ("tin", "kho.bc_tin", "kho.bc_tin_hint"),
    ("tep", "kho.bc_tep", "kho.bc_tep_hint"),
    ("trich", "kho.bc_trich", "kho.bc_trich_hint"),
    ("tab", "kho.bc_tab", ""),
    ("dong", "kho.bc_dong", ""),
    ("ngay", "kho.bc_ngay", ""),
    ("nguoi", "kho.bc_nguoi", ""),
    ("tra_loi", "kho.bc_tra_loi", ""),
    ("dia_chi", "kho.bc_dia_chi", "kho.bc_dia_chi_hint"),
    ("ma_tam", "kho.bc_ma_tam", ""),
    ("anh", "kho.bc_anh", ""),
];
const KINDS: [(&str, &str); 5] = [
    ("don", "kho.bc_of_order"),
    ("tep", "kho.bc_of_file"),
    ("nguoi", "kho.bc_of_person"),
    ("web", "kho.bc_of_web"),
    ("tam-thu", "kho.bc_of_plate"),
];

/// The boxes of one piece of evidence.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ProofForm {
    /// What the ids of its boxes start with.
    id: &'static str,
    kinds: &'static [&'static str],
    /// The store asks for evidence.
    pub on: bool,
    desk: Option<Desk>,
    kind: Signal<String>,
    /// `tin` or `tep`: what in the order shows it.
    place: Signal<String>,
    boxes: [Signal<String>; 12],
    /// The order the evidence came with, while its code is still the one in the box.
    order: Signal<Option<(String, i64)>>,
    wrong: Signal<Wrong>,
}

/// `table`: whose rows it is for.
pub(crate) fn use_proof(id: &'static str, table: &str) -> ProofForm {
    let desk = try_use_context::<Desk>();
    let kinds = ahw_core::plugin_kho_bc::kinds_of(table);
    ProofForm {
        id,
        kinds,
        on: desk.is_some_and(|d| (d.on)()),
        desk,
        kind: use_signal(|| kinds[0].to_owned()),
        place: use_signal(|| "tin".to_owned()),
        boxes: use_hook(|| BOXES.map(|_| Signal::new(String::new()))),
        order: use_signal(|| None),
        wrong: use_signal(|| None),
    }
}

impl ProofForm {
    fn value(self, key: &str) -> Signal<String> {
        let at = BOXES.iter().position(|b| b.0 == key);
        self.boxes[at.unwrap_or_default()]
    }

    /// The boxes on the screen now.
    fn shown(self) -> Vec<&'static str> {
        let mut all = needs(&self.kind.read(), *self.place.read() == "tep");
        if *self.kind.read() == "tam-thu" {
            all.push("anh");
        }
        all
    }

    /// The evidence in the boxes, or the first box that is not right.
    pub fn read(self) -> Result<Value, (&'static str, Fault)> {
        let code = self.value("don").peek().trim().to_owned();
        let order = (self.order.peek().as_ref())
            .filter(|o| o.0 == code)
            .map(|o| o.1);
        let typed = |k: &str| self.value(k).peek().clone();
        let by_file = *self.place.peek() == "tep";
        evidence(&self.kind.peek(), typed, by_file, order)
    }

    /// Adds the evidence to a change. False: a box is not right and says so.
    pub fn put(self, args: &mut Value) -> bool {
        if !self.on {
            return true;
        }
        match self.read() {
            Ok(v) => {
                args["bang_chung"] = v;
                true
            }
            Err((key, fault)) => {
                let label = (BOXES.iter().find(|b| b.0 == key)).map_or("", |b| t(b.1));
                let why = match fault {
                    Fault::Empty => format!("{} {}.", t("kho.bc_need"), label.to_lowercase()),
                    Fault::Day => t("kho.bc_bad_day").to_owned(),
                    Fault::Address => t("kho.bc_bad_address").to_owned(),
                };
                say(self.wrong, format!("{}-{key}", self.id), why);
                false
            }
        }
    }

    /// Nobody wrote anything in the boxes.
    pub fn blank(self) -> bool {
        self.boxes.iter().all(|b| b.peek().trim().is_empty())
    }

    /// Fills the boxes with evidence the store found or someone proposed.
    pub fn fill(mut self, from: &Row) {
        let of = |k: &str| from.get(k).map(text).unwrap_or_default();
        let kind = of("loai");
        if !self.kinds.contains(&kind.as_str()) {
            return;
        }
        let by_file = kind == "don" && !of("tep").is_empty();
        self.place
            .set(if by_file { "tep" } else { "tin" }.to_owned());
        self.kind.set(kind);
        for (key, ..) in BOXES {
            self.value(key).set(of(key));
        }
        let id = from.get("id_don").and_then(Value::as_i64);
        self.order.set(id.map(|id| (of("don"), id)));
        self.wrong.set(None);
    }

    /// The box on the screen that a refusal is about.
    fn at(self, refused: &Option<String>) -> Option<&'static str> {
        let why = refused.as_ref().filter(|_| self.on)?;
        let named = self.desk?.boxes(why);
        let named: Vec<&str> = (named.iter())
            .filter_map(|b| b.strip_prefix("bang_chung."))
            // The order is typed by its code; the store looks for it by its id.
            .map(|b| if b == "id_don" { "don" } else { b })
            .collect();
        (["loai"].into_iter().chain(self.shown())).find(|k| named.contains(k))
    }

    /// A refusal that is not about one of its boxes.
    pub fn left(self, refused: Option<String>) -> Option<String> {
        match self.at(&refused) {
            Some(_) => None,
            None => refused,
        }
    }
}

/// The evidence a change needs. Nothing for a store that does not keep any.
#[component]
pub(crate) fn ProofBox(
    proof: ProofForm,
    refused: Option<String>,
    on_enter: Option<Callback<()>>,
) -> Element {
    if !proof.on {
        return rsx! {};
    }
    let words = |list: &[(&str, &'static str)]| -> Vec<(String, String)> {
        (list.iter())
            .map(|(v, key)| ((*v).to_owned(), t(key).to_owned()))
            .collect()
    };
    let kinds: Vec<_> = (KINDS.into_iter())
        .filter(|k| proof.kinds.contains(&k.0))
        .collect();
    let at = proof.at(&refused);
    let shown = proof.shown();
    let boxes: Vec<_> = (shown.iter())
        .filter_map(|k| BOXES.iter().find(|b| b.0 == *k))
        .collect();
    let id = proof.id;
    rsx! {
        section { class: "flex min-w-0 flex-col gap-2.5 border-t border-[var(--border-c)] pt-3", "data-role": "kho-bang-chung",
            Choice { id: "{id}-loai", label: t("kho.bc_kind"), value: proof.kind, options: words(&kinds) }
            if let Some(why) = refused.clone().filter(|_| at == Some("loai")) {
                p { class: "text-xs text-[var(--err)]", role: "alert", {why} }
            }
            for (key, label, hint) in boxes.into_iter().copied() {
                div { key: "{key}", class: "contents",
                if matches!(key, "tin" | "tep") && *proof.kind.read() == "don" {
                    Choice { id: "{id}-noi", label: t("kho.bc_place"), value: proof.place, options: words(&[("tin", "kho.bc_in_message"), ("tep", "kho.bc_in_file")]) }
                }
                Field {
                    id: "{id}-{key}",
                    label: t(label),
                    value: proof.value(key),
                    wrong: proof.wrong,
                    hint: if hint.is_empty() { "" } else { t(hint) },
                    list: (key == "nguoi").then_some(PEOPLE),
                    date: key == "ngay",
                    refused: refused.clone().filter(|_| at == Some(key)),
                    on_enter,
                }
                }
            }
        }
    }
}

/// The five trace columns with their labels; nothing for a store that does not keep them.
pub(crate) fn trace_lines(v: &Trace) -> Vec<(&'static str, String)> {
    let all = [
        (t("kho.vet_who"), &v.ai_lam),
        (t("kho.vet_for"), &v.thay_mat),
        (t("kho.vet_run"), &v.luot),
        (t("kho.vet_rule"), &v.luat),
        (t("kho.vet_from"), &v.dua_vao),
    ];
    if all.iter().all(|c| c.1.is_none()) {
        return vec![];
    }
    // A line from before the store kept them; a new one without a run has none, and that is known.
    let old = v.ai_lam.as_deref().is_none_or(|s| s == t("kho.vet_old"));
    let none = t(if old { "kho.vet_old" } else { "kho.vet_none" });
    (all.into_iter())
        .map(|(k, s)| (k, s.clone().unwrap_or_else(|| none.to_owned())))
        .collect()
}

pub(crate) fn trace(v: &Trace) -> Element {
    let all = trace_lines(v);
    rsx! {
        if !all.is_empty() {
            dl { class: "kt-vet", "data-role": "kho-dau-vet",
                for (label, words) in all {
                    dt { key: "{label}", {label} }
                    dd { {words} }
                }
            }
        }
    }
}

/// Opens what a piece of evidence names. `said`: why a file did not open.
pub(crate) fn use_open(on_go: Callback<Go>, said: Signal<Option<String>>) -> Callback<Opens> {
    let desk = try_use_context::<Desk>();
    use_callback(move |what: Opens| match what {
        Opens::Message(order, tin) => {
            if let Some(mut d) = desk {
                d.message.set(tin.map(|n| (order.clone(), n)));
            }
            on_go.call((Place::new(Sec::Orders, Spot::Main), Some(order)));
        }
        Opens::File(path) => open_file(path, said),
        Opens::Web(page) => crate::plugin_form::open_link(&page),
    })
}

/// One piece of evidence, what is wrong with it, and what opens it.
#[component]
pub(crate) fn Evidence(line: ProofLine, on_open: Callback<Opens>) -> Element {
    let tag = |words: &'static str| {
        rsx! { span { class: "whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]", {words} } }
    };
    let to = line.opens();
    let gone = to == Some(Opens::File(None));
    let words = match &to {
        Some(Opens::Message(_, Some(_))) => Some("kho.bc_open_message"),
        Some(Opens::Message(_, None)) => Some("kho.bc_open_order"),
        Some(Opens::File(Some(_))) => Some("kho.bc_open_file"),
        Some(Opens::Web(_)) => Some("kho.bc_open_page"),
        _ => None,
    };
    let mut name = line.goi.clone().unwrap_or_default();
    // The store ends its words with the label shown below them.
    for label in ["kho.bc_moved", "kho.bc_unchecked"] {
        name = name.replace(&format!(" ({})", t(label)), "");
    }
    rsx! {
        div { class: "flex min-w-0 flex-col gap-1", "data-role": "kho-mot-bang-chung",
            p { class: "break-words", {name.clone()} }
            div { class: "flex flex-wrap items-center gap-1.5",
                if line.trang_thai == "de_nghi" {
                    {tag(t("kho.st_wait"))}
                }
                if line.doi_nguon {
                    {tag(t("kho.bc_moved"))}
                }
                if line.chua_doi_chieu {
                    {tag(t("kho.bc_unchecked"))}
                }
                if let (Some(words), Some(to)) = (words, to) {
                    button { class: SMALL, r#type: "button", "aria-label": "{t(words)}: {name}", onclick: move |_| on_open.call(to.clone()), {t(words)} }
                }
                if gone {
                    span { class: NOTE, {t("kho.file_gone")} }
                }
            }
        }
    }
}

/// A change that shows its old and new values before it is sent.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Ask {
    sure: Signal<Option<(&'static str, Vec<Diff>, Act)>>,
    nothing: Signal<bool>,
}

pub(crate) fn use_ask() -> Ask {
    Ask {
        sure: use_signal(|| None),
        nothing: use_signal(|| false),
    }
}

impl Ask {
    /// Asks before `act`; without a difference it says that nothing changed.
    pub fn edit(mut self, list: Vec<Diff>, act: Act) {
        self.nothing.set(list.is_empty());
        if !list.is_empty() {
            self.first(t("kho.sure_change"), list, act);
        }
    }

    pub fn first(mut self, words: &'static str, list: Vec<Diff>, act: Act) {
        self.sure.set(Some((words, list, act)));
        focus("#kho-thoi");
    }

    /// Takes the question back.
    pub fn forget(mut self) {
        self.sure.set(None);
        self.nothing.set(false);
    }

    /// Says that nothing changed, or takes that back.
    pub fn nothing(mut self, yes: bool) {
        self.nothing.set(yes);
    }

    pub fn is_open(self) -> bool {
        self.sure.read().is_some()
    }
}

#[component]
pub(crate) fn AskBox(ask: Ask, disabled: bool, act: Callback<Act>) -> Element {
    let mut sure = ask.sure;
    let mut keep = move || {
        sure.set(None);
        focus("#kho-ben-ten");
    };
    rsx! {
        if (ask.nothing)() {
            p { class: NOTE, role: "status", {t("kho.nothing_changed")} }
        }
        if let Some((words, list, what)) = sure() {
            div {
                class: "flex flex-col gap-2 rounded-lg border border-[var(--warn)] bg-[var(--bg)] p-3",
                role: "alertdialog",
                "aria-label": words,
                "data-role": "kho-chac",
                onkeydown: move |e: KeyboardEvent| {
                    if e.key() == Key::Escape {
                        e.stop_propagation();
                        keep();
                    }
                },
                p { class: LABEL, {words} }
                Changes { list }
                div { class: "flex justify-end gap-2",
                    button { id: "kho-thoi", class: BTN, r#type: "button", onclick: move |_| keep(), {t("kho.cancel")} }
                    button { class: MAIN, r#type: "button", "data-role": "kho-ghi", disabled, onclick: move |_| {
                        let what = what.clone();
                        sure.set(None);
                        act.call(what);
                    }, {t("kho.write")} }
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use serde_json::json;

    /// Draws `body` with a store that keeps evidence and a person who gave this name.
    pub(crate) fn desk(person: &str) -> Desk {
        use_context_provider(|| {
            let mut d = Desk::new(person.to_owned());
            d.on.set(true);
            let why = "Đơn 900112 không có tin «41».".to_owned();
            d.refusal.set((why, vec!["bang_chung.tin".into()]));
            d
        })
    }

    fn draw(app: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        // What a hook set while drawing is on the page after another round.
        dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    fn row(v: Value) -> Row {
        v.as_object().unwrap().clone()
    }

    /// Shows what a form puts in a change.
    fn put(proof: ProofForm) -> Element {
        let got = use_hook(|| {
            let mut v = json!({ "hanh_dong": "sua" });
            (proof.put(&mut v), v.to_string())
        });
        rsx! {
            ProofBox { proof, refused: None }
            output { "{got.0} {got.1}" }
        }
    }

    #[test]
    fn kn_34_without_evidence_nothing_is_sent_and_the_box_says_so() {
        let h = draw(|| {
            desk("An");
            put(use_proof("bc", "be_90"))
        });
        holds(
            &h,
            &["<output>false", "id=\"bc-don\"", "aria-invalid=\"true\""],
        );
        assert!(!h.contains("bang_chung"), "{h}");
        // A web page shows no bend number: it is no choice.
        assert!(!h.contains("value=\"web\""), "{h}");
        let h = draw(|| {
            desk("An");
            let proof = use_proof("bc", "be_thu");
            rsx! { ProofBox { proof, refused: None } }
        });
        holds(&h, &["bc-ma_tam"]);
        assert!(!h.contains("bc-don"), "{h}");
    }

    #[test]
    fn whole_evidence_goes_with_the_change() {
        let h = draw(|| {
            desk("An");
            let proof = use_proof("bc", "khuon");
            use_hook(|| {
                proof.fill(&row(json!({ "loai": "don", "don": "900112", "id_don": 7, "tin": "4", "trich": "đo lại" })));
            });
            put(proof)
        });
        holds(&h, &["<output>true", "bang_chung", "id_don", "đo lại"]);
    }

    /// An older store has no place for it and must not get it.
    #[test]
    fn a_store_without_evidence_is_sent_the_change_alone() {
        let h = draw(|| put(use_proof("bc", "khuon")));
        assert!(h.contains("<output>true") && !h.contains("bc-don"), "{h}");
        assert!(!h.contains("bang_chung"), "{h}");
    }

    #[test]
    fn a_refusal_stands_at_its_box_and_not_twice() {
        fn app() -> Element {
            desk("An");
            let proof = use_proof("bc", "khuon");
            use_hook(|| {
                proof.fill(&row(
                    json!({ "loai": "don", "don": "900112", "tin": "41", "trich": "đo lại" }),
                ));
            });
            let said = |s: &str| Some(s.to_owned());
            let (at, all) = ("Đơn 900112 không có tin «41».", "Không có gì thay đổi.");
            rsx! {
                ProofBox { proof, refused: said(at) }
                output { "{proof.left(said(at)):?} {proof.left(said(all)):?}" }
            }
        }
        let h = draw(app);
        holds(
            &h,
            &[
                "bc-tin-loi",
                "không có tin «41»",
                "value=\"41\"",
                "đo lại",
                "None Some",
            ],
        );
        assert_eq!(h.matches("không có tin «41»").count(), 1, "{h}");
    }

    /// The store names the boxes; one that is not on the screen, or an older refusal, is said below.
    #[test]
    fn a_refusal_goes_to_the_box_the_store_names_and_to_no_other() {
        #[component]
        fn App(boxes: Vec<String>, last: bool) -> Element {
            let mut d = desk("An");
            use_hook(|| {
                let why = if last {
                    "Không được."
                } else {
                    "Câu khác."
                };
                d.refusal.set((why.into(), boxes));
            });
            let proof = use_proof("bc", "khuon");
            let said = Some("Không được.".to_owned());
            let left = proof.left(said.clone()).is_some();
            rsx! { ProofBox { proof, refused: said } output { "{left}" } }
        }
        let at = |boxes: &[&str], last: bool| {
            let boxes = boxes.iter().map(|b| (*b).to_owned()).collect();
            let mut dom = VirtualDom::new_with_props(App, AppProps { boxes, last });
            dom.rebuild_in_place();
            dom.render_immediate(&mut dioxus::dioxus_core::NoOpMutations);
            dioxus_ssr::render(&dom)
        };
        let h = at(&["bang_chung.trich"], true);
        holds(&h, &["bc-trich-loi", "<output>false"]);
        // Of two boxes the first on the screen; the id of an order is its code to a person.
        let h = at(&["bang_chung.trich", "bang_chung.id_don"], true);
        assert!(
            h.contains("bc-don-loi") && !h.contains("bc-trich-loi"),
            "{h}"
        );
        for h in [
            at(&["bang_chung.ma_tam"], true),
            at(&["trich"], true),
            at(&["bang_chung.trich"], false),
        ] {
            assert!(h.contains("<output>true") && !h.contains("-loi\""), "{h}");
        }
    }

    #[test]
    fn the_name_is_asked_once_and_the_change_waits_for_it() {
        fn sent(person: &str) -> Element {
            let d = desk(person);
            let mut got = use_signal(|| "chưa gửi".to_owned());
            let send = use_callback(move |a: Act| got.set(a.1.to_string()));
            use_hook(|| d.send(("du-lieu", json!({ "hanh_dong": "sua" }), None), send));
            rsx! { output { "{got}" } if d.held.read().is_some() { "đang chờ tên" } }
        }
        let h = draw(|| sent("An"));
        holds(&h, &["dau_vet", "thay_mat", "An"]);
        let h = draw(|| sent(""));
        holds(&h, &["chưa gửi", "đang chờ tên"]);
    }

    #[test]
    fn the_history_says_who_for_whom_by_what_and_from_what() {
        let of = |v: Value| trace_lines(&serde_json::from_value(v).unwrap());
        let new = of(
            json!({ "ai_lam": "Skill", "thay_mat": "An", "luot": "L-1", "luat": "GC-03", "dua_vao": "Đơn 900112" }),
        );
        let words: Vec<String> = new.into_iter().map(|(k, v)| format!("{k}: {v}")).collect();
        let want = [
            "Ai làm: Skill",
            "Thay mặt ai: An",
            "Lượt chạy: L-1",
            "Theo luật: GC-03",
            "Dựa vào: Đơn 900112",
        ];
        assert_eq!(words, want);
        let old = of(json!({ "ai_lam": "Chưa ghi", "thay_mat": null }));
        assert!(
            old.len() == 5 && old.iter().all(|l| l.1 == "Chưa ghi"),
            "{old:?}"
        );
        // A person's change has no run: that is known, not forgotten.
        let by_hand = of(json!({ "ai_lam": "Người", "thay_mat": "An" }));
        assert_eq!(by_hand[2].1, "Không có");
        assert!(of(json!({ "viec": "sửa" })).is_empty());
    }

    #[test]
    fn kn_33_a_line_says_what_is_wrong_and_opens_its_source() {
        fn app() -> Element {
            let on_open = use_callback(|_: Opens| {});
            let line = |v: Value| serde_json::from_value::<ProofLine>(v).unwrap();
            rsx! {
                Evidence { line: line(json!({ "loai": "don", "loai_chu": "Tin Teams hoặc tệp của đơn", "goi": "Đơn 900112, tin 4", "trang_thai": "du", "doi_nguon": true, "mo": { "id_don": 7, "tin": 4 } })), on_open }
                Evidence { line: line(json!({ "loai": "don", "goi": "Đơn 900999, tin 2", "trang_thai": "de_nghi", "chua_doi_chieu": true })), on_open }
            }
        }
        let h = draw(app);
        holds(
            &h,
            &["Nguồn đã đổi", "Chưa đối chiếu", "Chờ xác nhận", "Mở tin"],
        );
        // There is nothing to open for an order the store does not have.
        assert_eq!(h.matches("<button").count(), 1, "{h}");
    }

    #[test]
    fn an_edit_shows_old_and_new_before_it_is_sent() {
        fn asked(list: Vec<Diff>) -> Element {
            let ask = use_ask();
            let mut sent = use_signal(|| 0);
            let act = use_callback(move |_: Act| sent += 1);
            use_hook(|| ask.edit(list, ("du-lieu", json!({}), None)));
            rsx! { AskBox { ask, disabled: false, act } output { "{sent}" } }
        }
        let h = draw(|| asked(vec![("Denta bẻ".into(), "2.6".into(), "2.8".into())]));
        holds(
            &h,
            &["kho-chac", "Denta bẻ", "2.6", "2.8", "kho-ghi", "<output>0"],
        );
        let h = draw(|| asked(vec![]));
        assert!(
            h.contains(t("kho.nothing_changed")) && !h.contains("kho-ghi"),
            "{h}"
        );
    }
}
