//! G18j 4.11 and article 6: the quick check of one plate against the store, the question it drafts for
//! the person in charge, the answer they gave, and the standards three equal answers propose. Only the
//! last two write, and only when a person says so. No question is sent from here.

use ahw_core::plugin_kho::Kho;
use ahw_core::plugin_kho_du::{DATA, answer, query, text};
use ahw_core::plugin_kho_kiem::{
    Broken, CHECK, Checked, Drafted, Past, Plate, Proposal, Proposals, Unchecked, reply,
};
use dioxus::prelude::*;
use serde_json::{Value, json};

use crate::files_menu::{FileShell, SystemShell};
use crate::plugin_kho::{
    CARD, Choice, Field, LABEL, MAIN, MATERIALS, NOTE, Panel, SMALL, Wrong, focus, say,
};
use crate::plugin_kho_bang::Talk;
use crate::plugin_kho_bc::{Desk, ProofBox, use_proof};
use crate::plugin_kho_cap::{place_of, place_of_table};
use crate::plugin_kho_ho_so::strict_tag;
use crate::plugin_kho_muc::{Facts, whole_table};
use crate::plugin_kho_tim::To;
use crate::strings::t;

const FIRMS: &str = "kho-ds-khach-kiem";
const DIES: &str = "kho-ds-khuon-kiem";
/// The boxes of a plate: what the store calls them, and their names.
const BOXES: [(&str, &str); 6] = [
    ("khach", "kho.c_customer"),
    ("vat_lieu", "kho.k_material"),
    ("do_day", "kho.k_thick"),
    ("khuon", "kho.k_die"),
    ("cach", "kho.k_hole"),
    ("don", "kho.k_order"),
];

/// What is typed in the panel; it is kept while the panel is closed.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Check {
    pub open: Signal<bool>,
    boxes: [Signal<String>; 6],
    /// Another kind of question: its group, and what is asked.
    group: Signal<String>,
    what: Signal<String>,
    wrong: Signal<Wrong>,
    /// What was sent: the last check, and the last question.
    ran: Signal<Option<Value>>,
    drafted: Signal<Option<Value>>,
}

pub(crate) fn use_check() -> Check {
    Check {
        open: use_signal(|| false),
        boxes: use_hook(|| BOXES.map(|_| Signal::new(String::new()))),
        group: use_signal(String::new),
        what: use_signal(String::new),
        wrong: use_signal(|| None),
        ran: use_signal(|| None),
        drafted: use_signal(|| None),
    }
}

/// Every plate has an answer of its own: an old verdict never stands beside new numbers.
fn named(args: &Value) -> String {
    format!("kiem:{args}")
}

impl Check {
    pub fn queries(self, facts: &Facts) -> Vec<Value> {
        if !(self.open)() {
            return vec![];
        }
        let mut all: Vec<Value> = (facts.table("khuon").iter())
            .flat_map(|b| whole_table("khuon", b.so_dong))
            .collect();
        all.push(query("de-nghi", CHECK, json!({ "hanh_dong": "de-nghi" })));
        for a in [&*self.ran.read(), &*self.drafted.read()] {
            all.extend(a.iter().map(|a| query(&named(a), CHECK, a.clone())));
        }
        all
    }

    pub fn close(mut self) {
        self.open.set(false);
    }

    /// The answer is written: the question is done with.
    pub fn answered(mut self) {
        self.drafted.set(None);
    }

    fn args(self, action: &str) -> Result<Value, &'static str> {
        let [khach, vat_lieu, do_day, khuon, cach, don] = self.boxes.map(|b| b.peek().clone());
        let plate = Plate {
            khach,
            vat_lieu,
            do_day,
            khuon,
            cach,
            don,
        };
        plate.args(action)
    }

    /// The arguments, or the box that is not a number says so.
    fn read(self, action: &str) -> Option<Value> {
        let key = match self.args(action) {
            Ok(a) => return Some(a),
            Err(key) => key,
        };
        let label = BOXES.iter().find(|b| b.0 == key).map_or("", |b| t(b.1));
        let label = label.split(" (").next().unwrap_or(label);
        say(
            self.wrong,
            format!("kk-{key}"),
            format!("{label}: {}", t("kho.k_number")),
        );
        None
    }
}

/// `Kết luận: Hỏi. Vướng 2 luật.` What was not checked is never called clear.
fn verdict(c: &Checked) -> String {
    let rest = match c.vuong.len() {
        0 => t("kho.k_clear").to_owned(),
        n => t("kho.k_broken").replace("{n}", &n.to_string()),
    };
    format!("{}: {}. {rest}", t("kho.k_verdict"), c.ket_luan)
}

fn unchecked(all: &[Unchecked]) -> Element {
    if all.is_empty() {
        return rsx! {};
    }
    let words: Vec<String> = (all.iter())
        .map(|c| format!("{}, {} {}", c.viec, t("kho.k_because"), c.vi))
        .collect();
    rsx! { p { class: "text-[var(--warn)]", {t("kho.k_unchecked")} ": {words.join(\"; \")}." } }
}

/// What an old order did: `900112 (Khách A, 2026-12-01), lỗ cách 4 mm, có rạch slit`.
fn past(p: &Past) -> String {
    let who: Vec<&str> = [p.cong_ty.as_str(), &p.ngay]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let mut all = vec![format!("{} ({})", p.don, who.join(", "))];
    if !p.cach.is_null() {
        all.push(t("kho.k_hole_at").replace("{n}", &text(&p.cach)));
    }
    all.extend(
        p.rach_slit
            .map(|yes| t(if yes { "kho.k_slit" } else { "kho.k_no_slit" }).to_owned()),
    );
    all.extend(p.cach_lam.clone().filter(|s| !s.is_empty()));
    all.join(", ")
}

/// The panel at the right.
#[component]
pub(crate) fn CheckPanel(
    check: Check,
    kho: Kho,
    facts: Facts,
    talk: Talk,
    disabled: bool,
    /// Makes a proposal a standard. It goes by the screen, so that the companies there are read again.
    approve: Callback<Value>,
    /// Why the store did not take it.
    turned: Option<String>,
    on_go: Callback<To>,
    close: Callback<()>,
) -> Element {
    let desk = try_use_context::<Desk>();
    let data = talk.data.read();
    let refused = (talk.refused)();
    let named_boxes = desk
        .zip(refused.as_ref())
        .map(|(d, why)| d.boxes(why))
        .unwrap_or_default();
    let at = |key: &str| {
        refused
            .clone()
            .filter(|_| named_boxes.iter().any(|b| b == key))
    };
    let ours = BOXES.iter().any(|b| at(b.0).is_some());
    let mut ran = check.ran;
    let mut drafted = check.drafted;
    // Where to go once it is drawn: a part that is new is not there yet when the button is pressed.
    let mut aim: Signal<Option<&'static str>> = use_signal(|| None);
    use_effect(move || {
        if let Some(s) = aim() {
            focus(s);
            aim.set(None);
        }
    });
    let run = use_callback(move |()| {
        drafted.set(None);
        let Some(a) = check.read("nhanh") else {
            // The last verdict is not about what the boxes say now.
            ran.set(None);
            return;
        };
        // The same plate again: the store may have changed since.
        if ran.peek().as_ref() == Some(&a) {
            talk.again.call(());
        } else {
            ran.set(Some(a));
        }
        aim.set(Some("#kho-kiem-kq"));
    });
    let ask = use_callback(move |other: bool| {
        let Some(mut a) = check.read("soan-hoi") else {
            return;
        };
        // The store needs these to draft anything.
        for key in ["khach", "vat_lieu", "do_day"] {
            if a.get(key).is_none() {
                return say(check.wrong, format!("kk-{key}"), t("kho.k_fill"));
            }
        }
        if other {
            for (key, s) in [("nhom", check.group), ("noi_dung", check.what)] {
                if s.peek().trim().is_empty() {
                    return say(check.wrong, format!("kk-{key}"), t("kho.k_fill"));
                }
                a[key] = s.peek().trim().into();
            }
        }
        if drafted.peek().as_ref() == Some(&a) {
            talk.again.call(());
        }
        drafted.set(Some(a));
        aim.set(Some("#kho-soan-ten"));
    });
    let checked = |a: &Value| answer::<Checked>(&data, &named(a));
    let result = check.ran.read().as_ref().map(checked);
    let no_die = (check.ran.read().as_ref()).is_some_and(|a| a.get("khuon").is_none());
    let question = check
        .drafted
        .read()
        .clone()
        .map(|a| (named(&a), answer::<Drafted>(&data, &named(&a))));
    let proposals = answer::<Proposals>(&data, "de-nghi")
        .unwrap_or_default()
        .de_nghi;
    let dies: Vec<String> = (Facts::read(&data).rows("khuon").iter())
        .filter_map(|r| r.get("ten").map(text))
        .collect();
    let waiting = |key: &'static str| {
        let words = if talk.settled {
            refused
                .clone()
                .unwrap_or_else(|| t("kho.ask_failed").to_owned())
        } else {
            t(key).to_owned()
        };
        rsx! { p { class: NOTE, role: "status", {words} } }
    };
    let law = |b: &Broken| {
        let to = place_of(&b.ma_id, &kho, &facts).map(To::Entry);
        let code = b.ma.clone();
        rsx! {
            div { key: "{b.ma}", class: "kt-vuong",
                div { class: "flex flex-wrap items-center gap-2",
                    {strict_tag(&b.muc)}
                    match to {
                        Some(to) => rsx! { button { class: "kt-lien", r#type: "button", onclick: move |_| on_go.call(to.clone()), {t("kho.k_see_law")} " {code}" } },
                        None => rsx! { span { {code} } },
                    }
                }
                p { class: "[overflow-wrap:anywhere]", {b.vi.clone()} }
            }
        }
    };
    let label = |i: usize| t(BOXES[i].1);
    let field = |i: usize, list: Option<&'static str>, decimal: bool| {
        let key = BOXES[i].0;
        rsx! { Field { id: "kk-{key}", label: label(i), value: check.boxes[i], wrong: check.wrong, list, decimal, refused: at(key), on_enter: run } }
    };
    rsx! {
        Panel {
            id: "kho-kiem",
            title: t("kho.k_title"),
            close,
            refused: refused.clone().filter(|_| !ours && question.is_none()),
            foot: rsx! {
                button { class: MAIN, r#type: "button", "data-role": "kho-kiem-chay", disabled, onclick: move |_| run.call(()), {t("kho.k_run")} }
            },
            datalist { id: FIRMS,
                for c in kho.cong_ty.iter() { option { key: "{c.id()}", value: c.ten.clone() } }
            }
            datalist { id: DIES,
                for d in dies { option { key: "{d}", value: d.clone() } }
            }
            p { class: NOTE, {t("kho.k_about")} }
            div { class: "kt-o2",
                {field(0, Some(FIRMS), false)}
                {field(1, Some(MATERIALS), false)}
                {field(2, None, true)}
                {field(3, Some(DIES), false)}
                {field(4, None, true)}
                {field(5, None, false)}
            }
            if let Some(result) = result {
                section { id: "kho-kiem-kq", class: "flex flex-col gap-2.5 border-t border-[var(--border-c)] pt-3", tabindex: "-1", "data-role": "kho-kiem-kq", "aria-label": t("kho.k_verdict"),
                    if let Some(c) = result {
                        p { class: "font-semibold", role: "status", {verdict(&c)} }
                        if !c.hieu.is_empty() {
                            p { {t("kho.k_meant")} ": "
                                {c.hieu.iter().map(|m| m.hieu.clone().unwrap_or_else(|| format!("«{}» {}", m.nhap, t("kho.k_unknown")))).collect::<Vec<_>>().join("; ")}
                                "."
                            }
                        }
                        for b in c.vuong.iter() { {law(b)} }
                        {unchecked(&c.chua_kiem)}
                        if no_die { p { class: "text-[var(--warn)]", {t("kho.k_no_die")} } }
                        if c.vuong.iter().any(|b| b.cau_hoi.is_some()) {
                            button { class: format!("self-start {SMALL}"), r#type: "button", "data-role": "kho-soan", disabled, onclick: move |_| ask.call(false), {t("kho.k_draft")} }
                        }
                        if !c.khong_kiem_o_day.is_empty() {
                            details {
                                summary { class: format!("cursor-pointer {NOTE}"), {t("kho.k_elsewhere").replace("{n}", &c.khong_kiem_o_day.len().to_string())} }
                                ul { class: "kt-ke",
                                    for e in c.khong_kiem_o_day.iter() { li { key: "{e.ma}", "{e.ma}: {e.khi}" } }
                                }
                            }
                        }
                    } else {
                        {waiting("plugintab.loading")}
                    }
                }
            }
            details { "data-role": "kho-hoi-khac",
                summary { class: format!("cursor-pointer {LABEL}"), {t("kho.k_other")} }
                div { class: "flex flex-col gap-2.5 pt-2",
                    Field { id: "kk-nhom", label: t("kho.k_group"), value: check.group, wrong: check.wrong, refused: at("nhom") }
                    Field { id: "kk-noi_dung", label: t("kho.k_what"), value: check.what, wrong: check.wrong, refused: at("noi_dung") }
                    button { class: format!("self-start {SMALL}"), r#type: "button", disabled, onclick: move |_| ask.call(true), {t("kho.k_draft")} }
                }
            }
            if let Some((key, q)) = question {
                section { class: "flex flex-col gap-2.5 border-t border-[var(--border-c)] pt-3", "data-role": "kho-soan-kq",
                    h3 { id: "kho-soan-ten", class: "font-semibold", tabindex: "-1", {t("kho.k_question")} }
                    if let Some(q) = q {
                        Question { key: "{key}", draft: q.clone(), order: check.boxes[5], talk, disabled, facts: facts.clone(), on_go }
                        if q.cau_hoi.is_none() {
                            for b in q.luat.iter() { {law(b)} }
                        }
                        {unchecked(&q.chua_kiem)}
                    } else {
                        {waiting("plugintab.loading")}
                    }
                }
            }
            if !proposals.is_empty() {
                Offers { all: proposals, disabled, approve, refused: turned }
            }
        }
    }
}

/// The question to copy, the orders it goes by, and the boxes for the answer.
#[component]
fn Question(
    draft: Drafted,
    order: Signal<String>,
    talk: Talk,
    disabled: bool,
    facts: Facts,
    on_go: Callback<To>,
) -> Element {
    let mut copied = use_signal(|| false);
    let how = use_signal(String::new);
    let wrong: Signal<Wrong> = use_signal(|| None);
    let code = use_signal(|| order.peek().clone());
    let proof = use_proof("kk-bc", "truong_hop");
    let Some(words) = draft.cau_hoi.clone() else {
        return rsx! { p { {t("kho.k_no_question")} } };
    };
    let save = {
        let change = draft.ghi_tra_loi.clone();
        use_callback(move |()| {
            let Some(r) = &change else { return };
            for (id, s) in [("kk-cach-lam", how), ("kk-don-tra-loi", code)] {
                if s.peek().trim().is_empty() {
                    return say(wrong, id, t("kho.k_fill"));
                }
            }
            let mut a = reply(r, &how.peek(), &code.peek());
            if proof.put(&mut a) {
                talk.act.call((DATA, a));
            }
        })
    };
    let link = |p: &Past| {
        // The list of the orders with this code in its search: the store gives no id here.
        let to = place_of_table("don", &facts).map(|mut place| {
            place.as_table = true;
            To::Table {
                table: "don".into(),
                place,
                words: p.don.clone(),
            }
        });
        let words = past(p);
        rsx! {
            match to.filter(|_| !p.don.is_empty()) {
                Some(to) => rsx! { button { class: "kt-lien", r#type: "button", onclick: move |_| on_go.call(to.clone()), {words} } },
                None => rsx! { span { {words} } },
            }
        }
    };
    let options: Vec<(String, String)> = [(String::new(), t("kho.k_pick").to_owned())]
        .into_iter()
        .chain(draft.cach_lam_chon.iter().map(|s| (s.clone(), s.clone())))
        .collect();
    let bad = (wrong.read().as_ref())
        .filter(|w| w.0 == "kk-cach-lam")
        .map(|w| w.1.clone());
    let text_to_copy = words.clone();
    rsx! {
        p { class: format!("whitespace-pre-wrap select-text [overflow-wrap:anywhere] {CARD}"), "data-role": "kho-cau-hoi", {words} }
        div { class: "flex flex-wrap items-center gap-2",
            button { class: SMALL, r#type: "button", "data-role": "kho-chep", onclick: move |_| {
                SystemShell.copy(&text_to_copy);
                copied.set(true);
            }, {t("kho.k_copy")} }
            span { class: NOTE, role: "status", if copied() { {t("kho.k_copied")} } }
        }
        p { class: NOTE, {t("kho.k_not_sent")} }
        if let Some(p) = &draft.tham_khao {
            p { {t("kho.k_goes_by")} ": " {link(p)} }
        }
        if !draft.nguoc.is_empty() {
            div { {t("kho.k_other_way")} ":"
                ul { class: "kt-ke",
                    for (i, p) in draft.nguoc.iter().enumerate() { li { key: "{i}", {link(p)} } }
                }
            }
        }
        if draft.ghi_tra_loi.is_some() {
            details { "data-role": "kho-tra-loi",
                summary { class: format!("cursor-pointer {LABEL}"), {t("kho.k_answer")} }
                div { class: "flex flex-col gap-2.5 pt-2",
                    p { class: NOTE, {t("kho.k_answer_about")} }
                    if draft.cach_lam_chon.is_empty() {
                        Field { id: "kk-cach-lam", label: t("kho.k_how"), value: how, wrong }
                    } else {
                        Choice { id: "kk-cach-lam", label: t("kho.k_how"), value: how, options }
                        if let Some(why) = bad {
                            span { class: "text-xs text-[var(--err)]", role: "alert", {why} }
                        }
                    }
                    Field { id: "kk-don-tra-loi", label: t("kho.c_order"), value: code, wrong }
                    ProofBox { proof, refused: (talk.refused)(), on_enter: save }
                    if let Some(why) = proof.left((talk.refused)()) {
                        p { class: "text-[var(--err)]", role: "alert", {why} }
                    }
                    button { class: format!("self-start {MAIN}"), r#type: "button", "data-role": "kho-ghi-tra-loi", disabled, onclick: move |_| save.call(()), {t("kho.k_save_answer")} }
                }
            }
        } else if let Some(why) = (talk.refused)() {
            p { class: "text-[var(--err)]", role: "alert", {why} }
        }
    }
}

/// KH-06: three equal answers of one company. A person adds the evidence and makes it a standard.
#[component]
fn Offers(
    all: Vec<Proposal>,
    disabled: bool,
    approve: Callback<Value>,
    refused: Option<String>,
) -> Element {
    // Only one is open: the boxes of the evidence are there once.
    let mut open: Signal<Option<String>> = use_signal(|| None);
    let proof = use_proof("kd-bc", "quy_chuan");
    let count = t("kho.k_offers").replace("{n}", &all.len().to_string());
    rsx! {
        section { class: "flex flex-col gap-2.5 border-t border-[var(--border-c)] pt-3", "data-role": "kho-de-nghi",
            h3 { class: "font-semibold", {count} }
            p { class: NOTE, {t("kho.k_offers_about")} }
            for p in all {
                {
                    let id = p.yeu_cau.to_string();
                    let here = *open.read() == Some(id.clone());
                    let orders: Vec<&str> = p.don.iter().map(|d| d.don.as_str()).collect();
                    let orders = orders.join(", ");
                    let change = p.yeu_cau.clone();
                    let save = move |()| {
                        let mut a = change.clone();
                        if proof.put(&mut a) {
                            approve.call(a);
                        }
                    };
                    rsx! {
                        div { key: "{id}", class: "kt-vuong",
                            p { b { {p.cong_ty.clone()} } ": {p.noi_dung}: {p.cach_lam}" }
                            p { class: NOTE, {t("kho.k_offer_from")} " {orders}" }
                            if here {
                                ProofBox { proof, refused: refused.clone() }
                                if let Some(why) = proof.left(refused.clone()) {
                                    p { class: "text-[var(--err)]", role: "alert", {why} }
                                }
                                button { class: format!("self-start {MAIN}"), r#type: "button", "data-role": "kho-ghi-de-nghi", disabled, onclick: move |_| save(()), {t("kho.k_make_standard")} }
                            } else {
                                button { class: format!("self-start {SMALL}"), r#type: "button", "data-role": "kho-mo-de-nghi", onclick: move |_| open.set(Some(id.clone())), {t("kho.k_open_offer")} }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_bang::use_kept_talk;
    use crate::plugin_kho_cap::tests::{coded, firms};

    /// The panel after these checks were sent and these answers came.
    fn drawn(boxes: [&'static str; 6], action: &'static str, answers: Value) -> String {
        #[component]
        fn App(boxes: [&'static str; 6], action: &'static str, answers: Value) -> Element {
            crate::plugin_kho_bc::tests::desk("An");
            let mut check = use_check();
            let none = use_callback(|()| {});
            let mut talk = use_kept_talk(vec![], None, 0, false, EventHandler::default(), none);
            use_hook(|| {
                for (mut b, v) in check.boxes.into_iter().zip(boxes) {
                    b.set(v.into());
                }
                let args = check.args(action).unwrap();
                let mut data = talk.data.write();
                for (k, v) in answers.as_object().unwrap() {
                    let k = if k == "nay" { named(&args) } else { k.clone() };
                    data.insert(k, v.clone());
                }
                if action == "nhanh" {
                    check.ran.set(Some(args));
                } else {
                    check.drafted.set(Some(args));
                }
            });
            let (on_go, close) = (use_callback(|_: To| {}), use_callback(|()| {}));
            let approve = use_callback(|_: Value| {});
            rsx! { CheckPanel { check, kho: firms(), facts: Facts::read(&coded()), talk, disabled: false, approve, turned: None, on_go, close } }
        }
        let mut dom = VirtualDom::new_with_props(
            App,
            AppProps {
                boxes,
                action,
                answers,
            },
        );
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    const PLATE: [&str; 6] = ["Khách A", "SUS304 2B", "2", "V12", "4", "900113"];

    /// KN 18: a plate without a die may be bent all the same, so that part is said to be unchecked.
    #[test]
    fn kn_18_an_empty_die_box_is_not_passed_in_silence() {
        let ok = || json!({ "nay": { "ket_luan": "Được" } });
        let words = "Chưa kiểm phần bẻ, vì ô khuôn để trống.";
        let h = drawn(["Khách A", "SUS304 2B", "2", "", "", ""], "nhanh", ok());
        holds(
            &h,
            &[
                "Kết luận: Được. Không vướng luật nào ở phần đã kiểm.",
                words,
            ],
        );
        let h = drawn(PLATE, "nhanh", ok());
        assert!(!h.contains(words), "{h}");
    }

    /// KN 18: the verdict, each law with how strict it is and a way to it, and what was not checked.
    #[test]
    fn kn_18_a_check_says_its_verdict_its_laws_and_what_it_did_not_check() {
        let v = json!({ "ket_luan": "Hỏi",
            "hieu": [{ "nhap": "Khách A", "hieu": "Khách A" }, { "nhap": "SUS9", "hieu": null }],
            "vuong": [{ "ma": "GC-07", "ma_id": "L-GC-07", "muc": "Hỏi", "vi": "Lỗ cách 4 mm, nhỏ hơn L nhỏ nhất 9 mm.", "cau_hoi": "Có rạch slit không?" },
                { "ma": "VL-08", "ma_id": "L-VL-08", "muc": "Báo", "vi": "Độ dày lạ." }],
            "chua_kiem": [{ "viec": "bẻ", "vi": "chưa nhập khuôn" }],
            "khong_kiem_o_day": [{ "ma": "VL-06", "khi": "Khổ tấm" }] });
        let h = drawn(PLATE, "nhanh", json!({ "nay": v }));
        holds(
            &h,
            &[
                "Kết luận: Hỏi. Vướng 2 luật.",
                "Khách A; «SUS9» kho chưa có.",
                "Xem luật GC-07",
                "text-[var(--warn)]\">Hỏi<",
                "text-[var(--accent-c)]\">Báo<",
                "Lỗ cách 4 mm",
                "Chưa kiểm được: bẻ, vì chưa nhập khuôn.",
                "Chưa kiểm ở đây: 1 luật",
                "VL-06: Khổ tấm",
                "kho-soan",
            ],
        );
        // Nothing broken is said of what was checked, and there is nothing to ask.
        let v = json!({ "ket_luan": "Được", "chua_kiem": [{ "viec": "phần bẻ", "vi": "chưa nhập khuôn" }] });
        let h = drawn(PLATE, "nhanh", json!({ "nay": v }));
        holds(
            &h,
            &[
                "Kết luận: Được. Không vướng luật nào ở phần đã kiểm.",
                "Chưa kiểm được: phần bẻ",
            ],
        );
        assert!(!h.contains("data-role=\"kho-soan\""), "{h}");
        // The answer about another plate is not shown.
        let h = drawn(PLATE, "nhanh", json!({ "kiem:{}": { "ket_luan": "Được" } }));
        assert!(!h.contains("Kết luận: "), "{h}");
    }

    /// KN 8: the question, the order it goes by, the ones that did otherwise, and where the answer goes.
    #[test]
    fn kn_8_a_question_is_copied_and_its_answer_written_with_evidence() {
        let v = json!({ "cau_hoi": "Đơn 900112 có rạch slit. Đơn này em làm như vậy có được không?",
            "tham_khao": { "ma_id": "D-LGB-1", "don": "900112", "cong_ty": "Khách A", "ngay": "2026-12-01", "tam": "T-1", "khuon": "V12", "cach": 4.5, "rach_slit": true },
            "nguoc": [{ "ma_id": "D-LGB-2", "don": "900100", "cong_ty": "Khách A", "ngay": "2026-11-01", "cach": 4, "rach_slit": false }],
            "luat": [], "chua_kiem": [],
            "ghi_tra_loi": { "hanh_dong": "them", "bang": "truong_hop", "dong": { "nhom": "Lỗ", "noi_dung": "Lỗ gần đường bẻ", "cach_lam": "", "don": "" } },
            "cach_lam_chon": ["Rạch スリット", "Không rạch スリット"] });
        let h = drawn(PLATE, "soan-hoi", json!({ "nay": v }));
        holds(
            &h,
            &[
                "Đơn này em làm như vậy có được không?",
                "kho-chep",
                t("kho.k_not_sent"),
                "900112 (Khách A, 2026-12-01), lỗ cách 4.5 mm, có rạch slit",
                "900100 (Khách A, 2026-11-01), lỗ cách 4 mm, không rạch slit",
                "<option value=\"Không rạch スリット\"",
                "id=\"kk-don-tra-loi\"",
                "kk-bc-loai",
                "kho-ghi-tra-loi",
            ],
        );
        // No text for a hole can be typed: only one of the two counts as the same answer.
        assert!(
            h.contains("<select") && !h.contains("<input data-o=\"true\" id=\"kk-cach-lam\""),
            "{h}"
        );
        // Nothing here sends.
        assert!(!h.contains(">Gửi"), "{h}");
        // A standard answers already: no question, but the law that says so.
        let v = json!({ "cau_hoi": null, "luat": [{ "ma": "KH-04", "ma_id": "L-KH-04", "muc": "Báo", "vi": "Theo quy chuẩn riêng." }] });
        let h = drawn(PLATE, "soan-hoi", json!({ "nay": v }));
        holds(&h, &[t("kho.k_no_question"), "Theo quy chuẩn riêng."]);
        assert!(!h.contains("kho-chep") && !h.contains("kho-tra-loi"), "{h}");
    }

    #[test]
    fn three_equal_answers_are_offered_as_a_standard_and_nothing_is_written_yet() {
        let one = json!({ "cong_ty": "Khách A", "nhom": "Lỗ", "noi_dung": "Khoan mồi", "cach_lam": "Không khoan",
            "don": [{ "don": "900112" }, { "don": "900113" }, { "don": "900114" }], "yeu_cau": { "hanh_dong": "them-quy-chuan" } });
        let h = drawn(PLATE, "nhanh", json!({ "de-nghi": { "de_nghi": [one] } }));
        holds(
            &h,
            &[
                "Khách A",
                ": Khoan mồi: Không khoan",
                "900112, 900113, 900114",
                "kho-mo-de-nghi",
            ],
        );
        assert!(
            !h.contains("kho-ghi-de-nghi") && !h.contains("kd-bc-loai"),
            "{h}"
        );
        assert!(!drawn(PLATE, "nhanh", json!({})).contains("kho-de-nghi"));
    }

    #[test]
    fn the_panel_asks_only_when_open_and_each_plate_by_itself() {
        fn app() -> Element {
            let mut check = use_check();
            let facts = Facts::read(&coded());
            let keys = |c: Check| {
                (c.queries(&facts).iter())
                    .map(|q| q["khoa"].as_str().unwrap().to_owned())
                    .collect::<Vec<_>>()
            };
            assert!(keys(check).is_empty());
            check.open.set(true);
            assert_eq!(keys(check), ["rows:khuon:0", "de-nghi"]);
            check.boxes[2].set("1,2".into());
            check.ran.set(check.args("nhanh").ok());
            let first = keys(check);
            check.boxes[2].set("1,6".into());
            check.ran.set(check.args("nhanh").ok());
            let next = keys(check);
            assert_eq!((first.len(), next.len()), (3, 3));
            assert_ne!(first[2], next[2]);
            rsx! {}
        }
        VirtualDom::new(app).rebuild_in_place();
    }
}
