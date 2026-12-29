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
use crate::plugin_kho_muc::{Facts, Place, Sec, Spot, whole_table};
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
        let [khach, vat_lieu, do_day, khuon, cach, don] = self.boxes.map(|b| b.read().clone());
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

    /// What was sent, while the boxes still say the same.
    fn stands(self, sent: Signal<Option<Value>>) -> Option<Value> {
        let sent = sent.read().clone()?;
        let mut now = self.args(sent["hanh_dong"].as_str()?).ok()?;
        for (key, s) in [("nhom", self.group), ("noi_dung", self.what)] {
            if sent.get(key).is_some() {
                now[key] = s.read().trim().into();
            }
        }
        (now == sent).then_some(sent)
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

/// The record of that order, when the store has a copy of it.
fn place_of_past(p: &Past) -> Option<To> {
    let id = Some(text(&p.id_don)).filter(|id| !id.is_empty())?;
    Some(To::Entry((Place::new(Sec::Orders, Spot::Main), Some(id))))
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
    // First to the first box of the panel itself.
    let mut aim = use_signal(|| Some("#kho-kiem [data-o]"));
    use_effect(move || {
        if let Some(s) = aim() {
            focus(s);
            aim.set(None);
        }
    });
    let run = use_callback(move |()| {
        drafted.set(None);
        let Some(a) = check.read("nhanh") else {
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
    let result = check.stands(check.ran).as_ref().map(checked);
    let question =
        (check.stands(check.drafted)).map(|a| (named(&a), answer::<Drafted>(&data, &named(&a))));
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
                    button { class: format!("self-start {SMALL}"), r#type: "button", "data-role": "kho-soan-khac", disabled, onclick: move |_| ask.call(true), {t("kho.k_draft")} }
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
        // Without a copy of the order: the list of the orders with this code in its search.
        let to = place_of_past(p).or_else(|| {
            let mut place = place_of_table("don", &facts)?;
            place.as_table = true;
            Some(To::Table {
                table: "don".into(),
                place,
                words: p.don.clone(),
            })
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
    use crate::hands::Page;
    use crate::plugin_kho::KhoScreen;
    use crate::plugin_kho_bang::use_kept_talk;
    use crate::plugin_kho_cap::tests::{coded, firms};
    use crate::plugin_tab::{Run, Target};
    use std::cell::RefCell;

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
        let v = json!({ "ket_luan": "Chưa đủ số để kết luận",
            "chua_kiem": [{ "viec": "bẻ", "vi": "chưa nhập khuôn" }] });
        let plate = ["Khách A", "SUS304 2B", "2", "", "", ""];
        let h = drawn(plate, "nhanh", json!({ "nay": v }));
        holds(
            &h,
            &[
                "Kết luận: Chưa đủ số để kết luận.",
                "Chưa kiểm được: bẻ, vì chưa nhập khuôn.",
            ],
        );
        // The reason is the store's, and it is said once.
        assert_eq!(h.matches("Chưa kiểm").count(), 1, "{h}");
        assert!(!h.contains("Kết luận: Được"), "{h}");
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

    /// The order a question goes by opens itself, not a list with its code in the search.
    #[test]
    fn an_order_the_question_goes_by_is_opened_by_its_id() {
        let p = |v: Value| place_of_past(&serde_json::from_value(v).unwrap());
        let to = (Place::new(Sec::Orders, Spot::Main), Some("7".to_owned()));
        assert_eq!(
            p(json!({ "don": "900112", "id_don": 7 })),
            Some(To::Entry(to))
        );
        // A case written down without an order leads nowhere.
        assert_eq!(p(json!({ "don": "" })), None);
    }

    thread_local! {
        /// What the screen sent, in order.
        static SENT: RefCell<Vec<Value>> = const { RefCell::new(vec![]) };
    }

    /// The change that was sent last.
    fn change() -> Option<Value> {
        SENT.with_borrow(|all| {
            all.iter()
                .rev()
                .map(|v| v["lenh"].clone())
                .find(|v| !v.is_null())
        })
    }

    fn proposal() -> Value {
        json!({ "cong_ty": "Khách A", "nhom": "Lỗ", "noi_dung": "Khoan mồi", "cach_lam": "Không khoan",
            "don": [{ "don": "900112" }, { "don": "900113" }, { "don": "900114" }],
            "yeu_cau": { "hanh_dong": "them-quy-chuan", "cong_ty": { "ten": "Khách A" }, "nhom": "khac",
                "noi_dung": "Khoan mồi: Không khoan", "can_cu": "Trả lời giống nhau 3 lần" } })
    }

    /// The whole screen in front of a store that answers at once.
    fn closed() -> Page {
        fn app() -> Element {
            let mut kho = use_signal(firms);
            let mut rev = use_signal(|| 0u32);
            let run = move |r: Run| {
                let Target::Query(stdin) = r.target else {
                    return;
                };
                let mut next = firms();
                if stdin["lenh"].is_null() {
                    let known = coded();
                    let said = (stdin["hoi"].as_array().unwrap().iter()).filter_map(|q| {
                        let key = q["khoa"].as_str().unwrap();
                        let v = match q["args"]["hanh_dong"].as_str() {
                            Some("nhanh") => json!({ "ket_luan": "Hỏi",
                                "vuong": [{ "ma": "GC-07", "ma_id": "L-GC-07", "muc": "Hỏi", "vi": "Lỗ sát mép.", "cau_hoi": "Rạch không?" }] }),
                            Some("soan-hoi") => json!({ "cau_hoi": "Có rạch slit không?" }),
                            Some("de-nghi") => json!({ "de_nghi": [proposal()] }),
                            _ => known.get(key)?.clone(),
                        };
                        Some((key.to_owned(), v))
                    });
                    next.hoi = Some(said.collect());
                } else {
                    next.xong = Some(
                        serde_json::from_value(json!({ "ban": 13, "viec": "thêm quy chuẩn" }))
                            .unwrap(),
                    );
                }
                SENT.with_borrow_mut(|all| all.push(stdin));
                kho.set(next);
                rev += 1;
            };
            rsx! { KhoScreen { title: "Kho", kho: kho(), lost: None, run, on_retry: |()| {}, disabled: false, rev: rev() } }
        }
        Page::new(app)
    }

    /// The same with the quick check open.
    fn screen() -> Page {
        let mut page = closed();
        page.press("kho-kiem-nut");
        page
    }

    const VERDICT: &str = "id=\"kho-kiem-kq\"";
    const QUESTION: &str = "id=\"kho-soan-ten\"";

    /// A verdict and a question never stand beside boxes they are not about.
    #[test]
    fn a_changed_box_takes_the_verdict_and_the_question_away() {
        for (key, _) in BOXES {
            let mut page = screen();
            for (i, (key, _)) in BOXES.iter().enumerate() {
                page.write(&format!("kk-{key}"), PLATE[i]);
            }
            page.press("kho-kiem-chay");
            page.press("kho-soan");
            let h = page.html();
            holds(
                &h,
                &[VERDICT, "Lỗ sát mép.", QUESTION, "Có rạch slit không?"],
            );
            page.write(&format!("kk-{key}"), "7");
            let h = page.html();
            assert!(!h.contains(VERDICT) && !h.contains(QUESTION), "{key}: {h}");
            page.press("kho-kiem-chay");
            let h = page.html();
            assert!(h.contains(VERDICT) && !h.contains(QUESTION), "{key}: {h}");
        }
    }

    #[test]
    fn a_question_about_something_else_goes_with_its_own_boxes_too() {
        let mut page = screen();
        for (key, words) in [("khach", "Khách A"), ("vat_lieu", "SPHC"), ("do_day", "2")] {
            page.write(&format!("kk-{key}"), words);
        }
        page.press("kho-kiem-chay");
        page.write("kk-nhom", "Lỗ");
        page.press("kho-soan-khac");
        // What is asked is still missing.
        assert!(!page.html().contains(QUESTION));
        page.write("kk-noi_dung", "Khoan mồi");
        page.press("kho-soan-khac");
        assert!(page.html().contains(QUESTION));
        let asked = SENT.with_borrow(|all| all.last().unwrap()["hoi"][0]["args"].clone());
        assert_eq!(
            (&asked["nhom"], &asked["noi_dung"]),
            (&json!("Lỗ"), &json!("Khoan mồi"))
        );
        page.write("kk-noi_dung", "Khoan mồi lỗ ren");
        let h = page.html();
        // The verdict is about the plate, and that is the same.
        assert!(h.contains(VERDICT) && !h.contains(QUESTION), "{h}");
    }

    /// KN 8: approving sends the store's own change with the evidence and who approved, once; undoing
    /// it names the version the store gave it.
    #[test]
    fn kn_8_an_approved_proposal_is_sent_with_its_evidence_and_can_be_undone() {
        let mut page = screen();
        page.press("kho-mo-de-nghi");
        page.press("kho-ghi-de-nghi");
        assert_eq!(change(), None, "no evidence, no change");
        for (key, words) in [
            ("don", "900112"),
            ("tin", "41"),
            ("trich", "không khoan mồi"),
        ] {
            page.write(&format!("kd-bc-{key}"), words);
        }
        page.press("kho-ghi-de-nghi");
        assert_eq!(change(), None, "nobody has said who approves");
        crate::company::SIGNED_IN.set("An".to_owned());
        page.press("kho-ai-doc");
        let mut args = proposal()["yeu_cau"].clone();
        args["bang_chung"] =
            json!({ "loai": "don", "don": "900112", "tin": "41", "trich": "không khoan mồi" });
        args["dau_vet"] = json!({ "ai": "nguoi", "thay_mat": "An" });
        assert_eq!(
            change(),
            Some(json!({ "cong_cu": "cong-ty", "args": args }))
        );
        page.press("kho-hoan-tac");
        let undo = change().unwrap();
        assert_eq!(undo["cong_cu"], "tu-vung");
        assert_eq!(
            (&undo["args"]["hanh_dong"], &undo["args"]["ban"]),
            (&json!("hoan-tac"), &json!(13))
        );
    }

    /// Enter in a box checks, Escape in the search empties it: no mouse is needed.
    #[test]
    fn the_check_and_the_search_work_from_the_keyboard() {
        let mut page = screen();
        page.write("kk-do_day", "2");
        page.key("kk-do_day", Key::Enter);
        assert!(page.html().contains(VERDICT));
        page.write("kho-tim-het", "sus");
        assert!(page.html().contains("data-role=\"kho-kq\""));
        page.key("kho-tim-het", Key::Escape);
        let h = page.html();
        assert!(
            !h.contains("data-role=\"kho-kq\"") && h.contains(VERDICT),
            "{h}"
        );
        page.key("kho-kiem", Key::Escape);
        assert!(!page.html().contains("id=\"kk-do_day\""));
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

    /// A failed check inside a component is caught by the screen: what was sent is read outside it.
    #[test]
    fn the_panel_asks_only_when_open_and_each_plate_by_itself() {
        let asked = || {
            SENT.with_borrow(|all| {
                (all.iter())
                    .flat_map(|v| v["hoi"].as_array().cloned().unwrap_or_default())
                    .map(|q| q["khoa"].as_str().unwrap().to_owned())
                    .filter(|k| k == "de-nghi" || k == "rows:khuon:0" || k.starts_with("kiem:"))
                    .collect::<Vec<_>>()
            })
        };
        let mut page = closed();
        assert_eq!(asked(), [""; 0]);
        page.press("kho-kiem-nut");
        assert_eq!(asked(), ["rows:khuon:0", "de-nghi"]);
        for thick in ["1,2", "1,6"] {
            page.write("kk-do_day", thick);
            page.press("kho-kiem-chay");
        }
        let all = asked();
        assert_eq!(all.len(), 4, "{all:?}");
        assert!(all[2].contains("1.2") && all[3].contains("1.6"), "{all:?}");
    }
}
