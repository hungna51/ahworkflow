//! G18j 6.7: the holes near a bend line the store measured in the drawings of finished orders. A row
//! the store is not sure about says why, and is no reference.

use ahw_core::plugin_kho::Kho;
use ahw_core::plugin_kho_du::{answer, text};
use ahw_core::plugin_kho_kiem::{Hole, Holes as Found, holes_query};
use dioxus::prelude::*;

use crate::plugin_kho::{BOX, BTN, COMPANIES, MATERIALS, MINOR, NOTE};
use crate::plugin_kho_bang::{Note, Pager, use_settled_text, use_talk};
use crate::plugin_kho_cap::IdButton;
use crate::plugin_kho_don::{HEAD, TD};
use crate::plugin_kho_ho_so::Go;
use crate::plugin_kho_muc::{Place, Sec, Spot};
use crate::plugin_tab::Run;
use crate::strings::t;

/// What is typed in a box, and what the store is asked once the typing stops, from the first page on.
fn use_filter(mut from: Signal<u64>) -> (Signal<String>, Signal<String>) {
    let typed = use_signal(String::new);
    let mut asked = use_signal(String::new);
    use_settled_text(
        typed,
        use_callback(move |s: String| {
            if *asked.peek() != s {
                asked.set(s);
                from.set(0);
            }
        }),
    );
    (typed, asked)
}

#[component]
pub(crate) fn Holes(
    kho: Option<Kho>,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    on_go: Callback<Go>,
    /// Its heading.
    children: Element,
) -> Element {
    let mut from = use_signal(|| 0u64);
    let mut unsure = use_signal(|| false);
    let (firm_typed, firm) = use_filter(from);
    let (material_typed, material) = use_filter(from);
    let (die_typed, die) = use_filter(from);
    let boxes = [
        (firm_typed, Some(COMPANIES), "kho.c_customer"),
        (material_typed, Some(MATERIALS), "kho.c_material"),
        (die_typed, None, "kho.dies"),
    ];
    let talk = use_talk(
        vec![holes_query(
            [&firm.read(), &material.read(), &die.read()],
            unsure(),
            from(),
        )],
        kho.as_ref(),
        rev,
        disabled,
        run,
        use_callback(|()| {}),
    );
    let found = answer::<Found>(&talk.data.read(), "lo");
    let refused = (talk.refused)();
    rsx! {
        section { class: "flex min-w-0 flex-1 flex-col gap-2.5", "data-role": "kho-lo",
            {children}
            p { class: NOTE, {t("kho.holes_about")} }
            div { class: "flex flex-wrap items-center gap-2",
                for (mut typed, list, words) in boxes {
                    input {
                        key: "{words}",
                        class: format!("{BOX} [@container(min-width:860px)]:w-[190px]"),
                        r#type: "search",
                        list,
                        "aria-label": t(words),
                        placeholder: t(words),
                        value: typed(),
                        oninput: move |e| typed.set(e.value()),
                    }
                }
                button {
                    class: format!("{BTN} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                    r#type: "button",
                    "aria-pressed": unsure().to_string(),
                    onclick: move |_| {
                        unsure.toggle();
                        from.set(0);
                    },
                    {t("kho.holes_unsure")}
                }
            }
            div {
                id: "kho-khung",
                class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                tabindex: "0",
                "aria-label": t("kho.list"),
                "aria-busy": (!talk.settled).to_string(),
                match found.clone().filter(|_| refused.is_none()) {
                    Some(f) if f.lo.is_empty() => rsx! { Note { words: t("kho.holes_none") } },
                    Some(f) => rsx! { HoleRows { all: f.lo, on_go } },
                    None if talk.settled && refused.is_none() => rsx! { Note { words: t("kho.ask_failed"), on_retry: talk.again } },
                    None if talk.settled => rsx! {},
                    None => rsx! { Note { words: t("plugintab.loading"), loading: true } },
                }
            }
            if let Some(f) = found.filter(|_| refused.is_none()) {
                Pager { from: from(), shown: f.lo.len(), total: f.tong, turn: move |to| from.set(to) }
            }
            if let Some(why) = refused {
                p { class: "shrink-0 break-words text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

#[component]
fn HoleRows(all: Vec<Hole>, on_go: Callback<Go>) -> Element {
    // Name, and whether a narrow list leaves the column out.
    let heads = [
        ("kho.c_order", false),
        ("kho.c_customer", true),
        ("kho.c_plate", false),
        ("kho.c_material", true),
        ("kho.c_thick", true),
        ("kho.dies", true),
        ("kho.c_hole_at", false),
        ("kho.c_l_min", true),
        ("kho.c_slit", false),
        ("kho.c_done", true),
    ];
    let class = |base: &str, minor: bool| {
        if minor {
            format!("{base} {MINOR}")
        } else {
            base.to_owned()
        }
    };
    // One the store does not know is said, not left empty.
    let or_unsure = |s: String| {
        if s.is_empty() {
            t("kho.unsure").to_owned()
        } else {
            s
        }
    };
    // Eleven columns: a long name takes two lines, so that the table fits beside the tree.
    let head = HEAD.replace("whitespace-nowrap", "align-bottom");
    let line = format!("{TD} whitespace-nowrap");
    rsx! {
        table { class: "w-full border-collapse", "data-role": "kho-bang",
            thead {
                tr {
                    for (key, minor) in heads {
                        th { key: "{key}", class: class(&head, minor), scope: "col", {t(key)} }
                    }
                    th { class: class(&head, true), scope: "col", {t("kho.code")} }
                }
            }
            for h in all {
                tbody { key: "{h.ma_id}", "data-k": h.ma_id.clone(),
                    tr {
                        td { class: line.clone(),
                            button { class: "kt-lien", r#type: "button", onclick: {
                                let to = (Place::new(Sec::Orders, Spot::Main), Some(text(&h.id_don)));
                                move |_| on_go.call(to.clone())
                            }, {h.don.clone()} }
                        }
                        td { class: class(TD, true), {h.cong_ty.clone()} }
                        td { class: TD, {h.tam.clone()} }
                        td { class: class(TD, true), {h.vat_lieu.clone()} }
                        td { class: class(TD, true), {text(&h.do_day)} }
                        td { class: class(&line, true), {or_unsure(h.khuon.clone())} }
                        td { class: TD, {or_unsure(text(&h.cach))} }
                        td { class: class(TD, true), {or_unsure(text(&h.l_min))} }
                        td { class: line.clone(), {t(match h.rach_slit { Some(true) => "kho.yes", Some(false) => "kho.no", None => "kho.unsure" })} }
                        td { class: class(&line, true), {h.ngay_xong.clone()} }
                        td { class: class(TD, true), IdButton { ma: h.ma_id.clone(), short: true } }
                    }
                    if h.unsure() && !h.ly_do.is_empty() {
                        tr {
                            td { class: "px-3 pb-2 text-[var(--warn)]", colspan: "11", {t("kho.unsure")} ", " {t("kho.k_because")} " {h.ly_do}" }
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
    use crate::plugin_kho_cap::tests::coded;
    use crate::plugin_kho_cap::{place_of_table, table_name};
    use crate::plugin_kho_muc::{Facts, HOLES, Sheet, sheets};
    use serde_json::json;

    #[test]
    fn an_unsure_hole_says_why_in_a_line_of_its_own() {
        fn app() -> Element {
            let on_go = use_callback(|_: Go| {});
            let all: Vec<Hole> = serde_json::from_value(json!([
                { "ma_id": "D-LGB-0001", "id_don": 7, "don": "900112", "cong_ty": "Khách A", "tam": "T-1", "do_day": 2, "khuon": "V12", "cach": 4.5, "l_min": 9, "rach_slit": true, "ngay_xong": "2026-12-01", "ly_do": "" },
                { "ma_id": "D-LGB-0002", "id_don": 8, "don": "900113", "tam": "T-2", "do_day": 2, "khuon": null, "cach": 5, "l_min": null, "rach_slit": false, "ly_do": "bản vẽ không ghi khuôn (V=...)" }])).unwrap();
            rsx! { HoleRows { all, on_go } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        let (sure, not) = h.split_once("900113").unwrap();
        assert!(
            sure.contains(">4.5<") && !sure.contains(t("kho.unsure")),
            "{h}"
        );
        assert!(
            not.contains("Chưa rõ, vì bản vẽ không ghi khuôn (V=...)"),
            "{h}"
        );
        // The die and its L: said, not left empty.
        assert_eq!(not.matches(">Chưa rõ<").count(), 2, "{h}");
    }

    #[test]
    fn the_holes_are_a_table_of_the_orders_only_where_the_store_measures_them() {
        let mut data = coded();
        let old = Facts::read(&data);
        assert!(!sheets(Sec::Orders, &old).contains(&Sheet::Holes));
        assert_eq!(place_of_table(HOLES, &old), None);
        let level = &mut data["bon-cap"]["cap"][2]["bang"];
        level
            .as_array_mut()
            .unwrap()
            .push(json!({ "ma": "D-LGB", "ten": HOLES, "so_dong": 41 }));
        let facts = Facts::read(&data);
        let place = place_of_table(HOLES, &facts).unwrap();
        assert_eq!(place, Place::new(Sec::Orders, Spot::Sheet(Sheet::Holes)));
        assert_eq!(place.table(&facts).as_deref(), Some(HOLES));
        assert!(sheets(Sec::Orders, &facts).contains(&Sheet::Holes));
        assert_eq!(table_name(HOLES, &facts), "Lỗ gần đường bẻ");
    }
}
