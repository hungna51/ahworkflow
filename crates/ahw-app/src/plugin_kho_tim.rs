//! G18j 4.8: the search across the whole store, at the top of every section. A click opens the very
//! row; "Xem cả bảng" opens its section with the same words in its own search.

use ahw_core::plugin_kho::{Company, Kho, fold};
use ahw_core::plugin_kho_kiem::{Found, FoundRow, FoundTable, as_written, find_query};
use dioxus::prelude::*;
use serde_json::Value;

use crate::plugin_kho::{BOX, NOTE, SMALL, focus, full_name};
use crate::plugin_kho_bang::{Talk, use_settled_text};
use crate::plugin_kho_bc::Desk;
use crate::plugin_kho_cap::{place_of, place_of_table};
use crate::plugin_kho_ho_so::Go;
use crate::plugin_kho_muc::{Facts, Place, Sec, Sheet, Spot, dot, thousands};
use crate::plugin_kho_skill::{SKILLS, with_skills};
use crate::strings::t;

/// Rows of one table among the results; the store sends no more.
const SHOWN: u64 = 3;

/// What a click in the results opens.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum To {
    Entry(Go),
    /// The list of `table` with these words in its own search.
    Table {
        table: String,
        place: Place,
        words: String,
    },
}

/// What is typed, and what the store is asked.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Words {
    typed: Signal<String>,
    asked: Signal<String>,
}

pub(crate) fn use_words() -> Words {
    let w = Words {
        typed: use_signal(String::new),
        asked: use_signal(String::new),
    };
    let mut asked = w.asked;
    use_settled_text(w.typed, use_callback(move |s: String| asked.set(s)));
    w
}

impl Words {
    pub fn query(self) -> Option<Value> {
        find_query(&self.asked.read())
    }

    fn clear(mut self) {
        self.typed.set(String::new());
        self.asked.set(String::new());
    }
}

/// The whole list a table is seen in, with `words` in its search. `None`: it has no list of its own.
fn list_of(table: &str, words: &str, kho: &Kho, facts: &Facts) -> Option<To> {
    let mut words = words.to_owned();
    let mut place = match table {
        // The store can list what its search counts.
        _ if facts.table(table).is_some_and(|b| b.read_only()) => {
            let sec = if table == "quy_chuan" {
                Sec::Firms
            } else {
                place_of_table(table, facts).map_or(Sec::Orders, |p| p.sec)
            };
            Place::new(sec, Spot::Sheet(Sheet::Data(table.to_owned())))
        }
        "tam_cong_doan" | "tam_hinh" | "tep" | "don_kho" => return None,
        SKILLS => Place::new(Sec::Skills, Spot::Main),
        // The plates are looked up by a material of the store.
        "tam" => {
            words = kho.material(&words)?.ten.clone();
            place_of_table(table, facts)?
        }
        _ => place_of_table(table, facts)?,
    };
    place.as_table = place.spot == Spot::Main;
    Some(To::Table {
        table: table.to_owned(),
        place,
        words,
    })
}

/// The list with the typed words in its search.
fn whole(b: &FoundTable, words: &str, kho: &Kho, facts: &Facts) -> Option<To> {
    let words = match b.dong.first() {
        // The table is found by its name: all of it.
        None => String::new(),
        // These two do not read as loosely as the search.
        Some(r) if ["don", "chat"].contains(&b.bang.as_str()) => ([&r.khop, &r.ten].into_iter())
            .map(|s| as_written(words, s))
            .find(|s| s != words.trim())
            .unwrap_or_else(|| words.trim().to_owned()),
        Some(_) => words.trim().to_owned(),
    };
    list_of(&b.bang, &words, kho, facts)
}

fn is_called(c: &Company, name: &str) -> bool {
    c.is_called(name)
        || [&full_name(c), &c.ten]
            .iter()
            .any(|n| fold(n) == fold(name))
}

/// Where a found row is worked with. Names and spellings lead to the entry they belong to; a row
/// without a page of its own to its list with only that row in it.
fn row_of(table: &str, row: &FoundRow, kho: &Kho, facts: &Facts) -> Option<To> {
    let own = place_of(&row.ma_id, kho, facts).filter(|go| go.1.is_some());
    let main = |sec, id| Some((Place::new(sec, Spot::Main), Some(id)));
    let named = || match table {
        SKILLS => main(Sec::Skills, row.ten.clone()),
        "vat_lieu" | "bi_danh" => main(Sec::Materials, kho.material(&row.ten)?.ten.clone()),
        "khach" | "khach_2" | "khach_ten" | "khach_nguon" => {
            let mut all = kho.cong_ty.iter();
            main(Sec::Firms, all.find(|c| is_called(c, &row.ten))?.id())
        }
        _ => None,
    };
    (own.or_else(named).map(To::Entry)).or_else(|| list_of(table, &row.ten, kho, facts))
}

/// The order and the message of `D-TC-7-41`: the record opens at that message.
fn message_of(table: &str, ma: &str) -> Option<(String, i64)> {
    let mut parts = ma
        .strip_prefix("D-TC-")
        .filter(|_| table == "chat")?
        .split('-');
    Some((parts.next()?.to_owned(), parts.next_back()?.parse().ok()?))
}

#[component]
pub(crate) fn Finder(
    words: Words,
    kho: Option<Kho>,
    facts: Facts,
    talk: Talk,
    on_go: Callback<To>,
) -> Element {
    let mut typed = words.typed;
    let asked = words.asked.read().trim().to_owned();
    let query = words.query();
    // The answer to what is in the box now, not to what was in it before.
    let found = query.as_ref().filter(|_| typed.read().trim() == asked);
    let found = found.and_then(|q| {
        let v = talk.data.read().get(q["khoa"].as_str()?)?.clone();
        let found = serde_json::from_value::<Found>(v).ok()?;
        Some(with_skills(found, facts.skills.as_ref(), &asked))
    });
    let desk = try_use_context::<Desk>();
    let go = use_callback(move |(to, message): (To, Option<(String, i64)>)| {
        words.clear();
        on_go.call(to);
        if let (Some(mut d), Some(m)) = (desk, message) {
            d.message.set(Some(m));
            // The message takes the focus, not the top of its order.
            d.aim.set(false);
        }
    });
    let status = match &found {
        Some(f) if f.muc.iter().all(|m| m.bang.is_empty()) => {
            t("kho.find_none").replace("{q}", &asked)
        }
        Some(f) => t("kho.find_n").replace("{n}", &thousands(f.tong)).replace(
            "{m}",
            &f.muc
                .iter()
                .map(|m| m.bang.len())
                .sum::<usize>()
                .to_string(),
        ),
        None if talk.settled && typed.read().trim() == asked => {
            (talk.refused)().unwrap_or_else(|| t("kho.ask_failed").to_owned())
        }
        None => t("plugintab.loading").to_owned(),
    };
    rsx! {
        div {
            class: "kt-tim",
            role: "search",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape && !typed.peek().is_empty() {
                    e.stop_propagation();
                    words.clear();
                    focus("#kho-tim-het");
                }
            },
            input {
                id: "kho-tim-het",
                class: BOX,
                r#type: "search",
                autocomplete: "off",
                placeholder: t("kho.find_hint"),
                "aria-label": t("kho.find_all"),
                value: typed(),
                oninput: move |e| typed.set(e.value()),
            }
            if find_query(&typed.read()).is_some() {
                div { class: "kt-kq", tabindex: "-1", "data-role": "kho-kq",
                    p { class: NOTE, role: "status", {status} }
                    if let (Some(f), Some(k)) = (found, kho) {
                        for part in f.muc {
                            for b in part.bang {
                                {table(&part.nhan, b, &asked, &k, &facts, go)}
                            }
                        }
                    }
                }
            }
        }
    }
}

type Click = Callback<(To, Option<(String, i64)>)>;

fn table(part: &str, b: FoundTable, asked: &str, kho: &Kho, facts: &Facts, go: Click) -> Element {
    let title = if part == b.nhan {
        b.nhan.clone()
    } else {
        format!("{part}: {}", b.nhan)
    };
    let all = (whole(&b, asked, kho, facts)).filter(|_| b.so > SHOWN || b.dong.is_empty());
    let rows = b.dong.iter().map(|r| {
        let words = rsx! {
            b { {r.ten.clone()} }
            // What matches is said only where the name does not show it.
            if !r.khop.is_empty() && !fold(&r.ten).contains(&fold(&r.khop)) {
                span { class: NOTE, "  {r.khop}" }
            }
        };
        let message = message_of(&b.bang, &r.ma_id);
        match row_of(&b.bang, r, kho, facts) {
            Some(to) => rsx! {
                button { class: "kt-ra", r#type: "button", onclick: move |_| go.call((to.clone(), message.clone())), {words} }
            },
            None => rsx! { p { class: "kt-ra", {words} } },
        }
    });
    rsx! {
        section { key: "{b.bang}",
            h2 {
                {dot(facts.level(&b.bang))}
                "{title} ({thousands(b.so)})"
                if let Some(to) = all {
                    button { class: SMALL, r#type: "button", "aria-label": "{t(\"kho.whole_table\")}: {title}", onclick: move |_| go.call((to.clone(), None)), {t("kho.whole_table")} }
                }
            }
            {rows}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_bang::use_kept_talk;
    use crate::plugin_kho_cap::tests::{coded, firms};
    use serde_json::json;

    fn row(ma: &str, ten: &str, khop: &str) -> FoundRow {
        serde_json::from_value(json!({ "ma_id": ma, "ten": ten, "khop": khop })).unwrap()
    }

    /// KN 14: a click in every part opens the very row, or the list with only that row.
    #[test]
    fn kn_14_a_found_row_of_every_part_opens_its_own_place() {
        let (kho, facts) = (firms(), Facts::read(&coded()));
        let main = |sec: Sec, id: &str| {
            Some(To::Entry((
                Place::new(sec, Spot::Main),
                Some(id.to_owned()),
            )))
        };
        let data = |sec: Sec, b: &str, ma: &str| {
            let place = Place::new(sec, Spot::Sheet(Sheet::Data(b.into())));
            Some(To::Entry((place, Some(ma.to_owned()))))
        };
        for (table, ma, ten, want) in [
            (
                "vat_lieu",
                "T-VL-0001",
                "SUS304 2B",
                main(Sec::Materials, "SUS304 2B"),
            ),
            (
                "bi_danh",
                "",
                "SUS304-2B",
                main(Sec::Materials, "SUS304 2B"),
            ),
            (
                "be_90",
                "D-BE-0045",
                "SUS 2",
                data(Sec::Bends, "be_90", "D-BE-0045"),
            ),
            ("cong_doan", "T-CD-0002", "Khoan", main(Sec::Works, "2")),
            ("khach", "T-KH-0001", "Khách A", main(Sec::Firms, "Khách A")),
            ("khach_nguon", "", "Khách A", main(Sec::Firms, "Khách A")),
            (
                "quy_chuan",
                "L-QC-0001",
                "V lớn hơn",
                main(Sec::Firms, "Khách A"),
            ),
            ("don", "D-DON-0007", "900208", main(Sec::Orders, "7")),
            ("tam", "D-TAM-7-A-1", "A-1", main(Sec::Orders, "7")),
            ("chat", "D-TC-7-41", "Lỗ gần bẻ", main(Sec::Orders, "7")),
            ("thuat_ngu", "T-TN-0007", "曲げ", main(Sec::Terms, "7")),
            (
                "gia_vat_lieu",
                "D-GVL-0001",
                "SUS",
                data(Sec::Prices, "gia_vat_lieu", "D-GVL-0001"),
            ),
            (
                "luat",
                "L-GC-07",
                "Lỗ gần",
                data(Sec::Levels, "luat", "L-GC-07"),
            ),
        ] {
            assert_eq!(
                row_of(table, &row(ma, ten, ""), &kho, &facts),
                want,
                "{table}"
            );
        }
        assert_eq!(message_of("chat", "D-TC-7-41"), Some(("7".into(), 41)));
        assert_eq!(message_of("don", "D-DON-0007"), None);
        // Gone from the store meanwhile: its list, with its name in the search.
        let got = row_of("khuon", &row("", "V99", ""), &kho, &facts);
        let mut place = Place::new(Sec::Dies, Spot::Main);
        place.as_table = true;
        let want = To::Table {
            table: "khuon".into(),
            place,
            words: "V99".into(),
        };
        assert_eq!(got, Some(want));
    }

    #[test]
    fn the_whole_table_opens_with_the_words_as_they_are_written_there() {
        let (kho, facts) = (firms(), Facts::read(&coded()));
        let b = |bang: &str, dong: Vec<FoundRow>| FoundTable {
            bang: bang.into(),
            nhan: "X".into(),
            so: 9,
            dong,
        };
        let words = |b: &FoundTable, q: &str| match whole(b, q, &kho, &facts) {
            Some(To::Table { words, place, .. }) => Some((words, place)),
            _ => None,
        };
        let (text, place) = words(
            &b("thuat_ngu", vec![row("", "表面", "Nghĩa: Bề mặt")]),
            "be mat",
        )
        .unwrap();
        assert_eq!((text.as_str(), place.as_table), ("be mat", true));
        // The list of the orders reads a code only as it is written.
        let order = vec![row("D-DON-0101", "Z-101", "Z-101")];
        assert_eq!(words(&b("don", order), "z 101").unwrap().0, "Z-101");
        let (_, place) = words(&b("be_90", vec![row("", "SUS", "")]), "sus").unwrap();
        assert!(!place.as_table);
        // Found by the name of the table: nothing is filtered away.
        assert_eq!(words(&b("khuon", vec![]), "khuôn").unwrap().0, "");
        // Plates are looked up by a material, and only by one.
        let plate = || vec![row("D-TAM-7-A1", "A1", "SUS304-2B")];
        assert_eq!(
            words(&b("tam", plate()), "sus304 2b").unwrap().0,
            "SUS304 2B"
        );
        assert_eq!(words(&b("tam", plate()), "A1"), None);
        assert_eq!(words(&b("tep", plate()), "a1"), None);
    }

    /// A store that can list what its search counts: every table opens, with the typed words.
    #[test]
    fn the_whole_table_of_plates_files_and_standards_opens_as_a_list() {
        let (kho, facts) = (
            firms(),
            Facts::read(&crate::plugin_kho_gia::tests::priced()),
        );
        for (table, sec) in [
            ("tam", Sec::Orders),
            ("tam_cong_doan", Sec::Orders),
            ("tam_hinh", Sec::Orders),
            ("tep", Sec::Orders),
            ("don_kho", Sec::Orders),
            ("quy_chuan", Sec::Firms),
        ] {
            let to = list_of(table, "a 1", &kho, &facts);
            let place = Place::new(sec, Spot::Sheet(Sheet::Data(table.into())));
            let want = To::Table {
                table: table.into(),
                place,
                words: "a 1".into(),
            };
            assert_eq!(to, Some(want));
            assert!(facts.table(table).is_some_and(|b| b.read_only()), "{table}");
        }
    }

    fn drawn(q: &'static str, answer: Value, refused: Option<&'static str>) -> String {
        #[component]
        fn App(q: &'static str, answer: Value, refused: Option<&'static str>) -> Element {
            let mut words = use_words();
            let none = use_callback(|()| {});
            let mut talk = use_kept_talk(vec![], None, 0, false, EventHandler::default(), none);
            use_hook(|| {
                words.typed.set(q.into());
                words.asked.set(q.into());
                if !answer.is_null() {
                    talk.data.write().insert(format!("tim:{q}"), answer);
                }
                talk.refused.set(refused.map(str::to_owned));
            });
            talk.settled = refused.is_some();
            let on_go = use_callback(|_: To| {});
            rsx! { Finder { words, kho: firms(), facts: Facts::read(&coded()), talk, on_go } }
        }
        let mut dom = VirtualDom::new_with_props(App, AppProps { q, answer, refused });
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    #[test]
    fn kn_14_results_stand_by_section_and_table_with_at_most_three_rows() {
        let line =
            |ma: &str, ten: &str, khop: &str| json!({ "ma_id": ma, "ten": ten, "khop": khop });
        let answer = json!({ "tong": 1206, "muc": [
            { "nhan": "Vật liệu", "bang": [
                { "bang": "vat_lieu", "nhan": "Vật liệu", "so": 1200, "dong": [line("T-VL-0001", "SUS304 2B", "SUS304"), line("T-VL-0002", "SPHC", "Cách viết: SUS304 giả")] },
                { "bang": "tep", "nhan": "Tệp", "so": 5, "dong": [line("X-1", "a.pdf", "")] }] },
            { "nhan": "Gia công", "bang": [{ "bang": "be_90", "nhan": "Bẻ 90°", "so": 1, "dong": [line("D-BE-0045", "SUS 2 V12", "")] }] }] });
        let h = drawn("sus304", answer, None);
        for words in [
            "1.206 dòng ở 3 bảng",
            "Vật liệu (1.200)",
            "Vật liệu: Tệp (5)",
            "Gia công: Bẻ 90° (1)",
            "Cách viết: SUS304 giả",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        // Said once: the name shows the match already.
        assert!(!h.contains("  SUS304<"), "{h}");
        // Only the table with more than three rows, and only one that has a list.
        assert_eq!(
            h.matches(&format!(">{}<", t("kho.whole_table"))).count(),
            1,
            "{h}"
        );
        assert_eq!(h.matches("<button class=\"kt-ra\"").count(), 3, "{h}");
        assert_eq!(h.matches("<p class=\"kt-ra\"").count(), 1, "{h}");
    }

    #[test]
    fn nothing_found_a_refusal_and_waiting_are_said() {
        let h = drawn("zzz", json!({ "tong": 0, "muc": [] }), None);
        assert!(h.contains("Không thấy «zzz» trong kho."), "{h}");
        let h = drawn("D-BE-9999", Value::Null, Some("Kho không có mã D-BE-9999."));
        assert!(h.contains("Kho không có mã D-BE-9999."), "{h}");
        let h = drawn("sus", Value::Null, None);
        assert!(h.contains(t("plugintab.loading")), "{h}");
        // One Latin letter asks nothing and shows nothing.
        assert!(!drawn("s", Value::Null, None).contains("kt-kq"));
    }
}
