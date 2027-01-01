//! The rows of the knowledge store that wait for a person, on a phone (G33 articles 14a to 14h). The
//! commands are those of `plugin_kho_cho.rs`; the store itself decides who may confirm.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use ahw_core::context::Context;
use ahw_core::plugin_kho::{Kho, is_kho_command};
use ahw_core::plugin_kho_bc::{DIFFERS, Fault, MOVED, NO_DATA, PROOF, evidence, signed};
use ahw_core::plugin_kho_du::{
    Message, ORDERS, Opens, Proof, ProofLine, Wait, Waits, answer, ask_stdin, query, text,
};
use ahw_core::plugin_tab::{TIMEOUT, TabBody};
use ahw_core::plugins::PluginManager;
use serde_json::{Map, Value, json};

use crate::company::{self, Who};
use crate::plugin_kho_cho::{AT_ONCE, MOST, SHEETS, answers, cell, found, offer, offered, whole};
use crate::plugin_tab::{Job, run_job};
use crate::strings::t;

pub struct Store<'a> {
    pub manager: &'a PluginManager,
    pub data_dir: &'a Path,
    pub ctx: Context,
}

/// What the phone wants done with a row, or with many.
#[derive(Debug, Clone, PartialEq)]
pub enum Do<'a> {
    Confirm,
    /// Settles the piece of evidence `id`; `keep` leaves the row as it is.
    Choose {
        id: &'a Value,
        keep: bool,
    },
    Fill {
        value: &'a str,
        who: &'a str,
        day: &'a str,
        none: bool,
    },
}

/// The reasons of one row, in the order the store gave them.
fn grouped(all: Vec<Wait>) -> Vec<Vec<Wait>> {
    let mut out: Vec<Vec<Wait>> = Vec::new();
    let mut at = std::collections::HashMap::new();
    for w in all {
        let i = *at.entry(w.ma.clone()).or_insert_with(|| {
            out.push(Vec::new());
            out.len() - 1
        });
        out[i].push(w);
    }
    out
}

fn proof_json(b: &ProofLine) -> Value {
    let (order, message) = match b.opens() {
        Some(Opens::Message(order, Some(at))) => (Some(order), Some(at)),
        _ => (None, None),
    };
    json!({ "chu": b.goi, "don": order, "tin": message, "doi": b.doi_nguon })
}

/// One row for the phone. `dau` is the mark of all it says: a row that changed since is not written.
fn row_json(lines: &[Wait]) -> Value {
    let first = &lines[0];
    let has = |why: &str| lines.iter().any(|w| w.vi == why);
    let clashes: Vec<Value> = {
        let mut seen = BTreeSet::new();
        (lines.iter().flat_map(|w| &w.khac_nhau))
            .filter(|c| seen.insert(c.id))
            .map(|c| {
                json!({
                    "id": c.id, "dang": text(&c.dang_dung), "ghi": text(&c.bang_chung_ghi),
                    "chu": c.goi,
                })
            })
            .collect()
    };
    let empty = lines.iter().find(|w| w.vi == NO_DATA);
    let kind = if !clashes.is_empty() {
        "chon"
    } else if empty.is_some() {
        "dien"
    } else if lines.iter().any(|w| offer(w).is_some()) || has(MOVED) {
        "xac_nhan"
    } else {
        "xem"
    };
    let proofs: Vec<Value> = (lines.iter().flat_map(|w| &w.de_nghi).map(proof_json))
        .chain(lines.iter().filter_map(found).map(|b| proof_json(&b)))
        .collect();
    let given = empty.map(answers).unwrap_or_default();
    let mut row = json!({
        "ma": first.ma,
        "ten": if first.dong.is_empty() { &first.ma } else { &first.dong },
        "bang": first.nhan,
        "ly_do": lines.iter().map(|w| w.vi.as_str()).collect::<Vec<_>>(),
        "kieu": kind,
        "co_kho": first.bang == SHEETS,
        // It may be confirmed together with others.
        "nhieu": !whole(lines, true).ids.is_empty(),
        "goi_y": lines.iter().map(offered).find(|s| !s.is_empty()),
        "nguon": first.nguon,
        "bang_chung": proofs,
        "chon": clashes,
        "tra_loi": given.iter().map(|(b, v)| json!({
            "id": b.o.get("id"), "gia_tri": v, "chu": b.goi,
            "nguoi": b.o.get("nguoi").map(text), "ngay": b.o.get("ngay").map(text),
        })).collect::<Vec<_>>(),
    });
    let mut h = DefaultHasher::new();
    row.to_string().hash(&mut h);
    row["dau"] = format!("{:x}", h.finish()).into();
    row
}

/// The change one press makes, as the page of the window sends it.
fn change(lines: &[Wait], what: &Do, old: Option<Value>) -> Result<Value, String> {
    let ma = &lines[0].ma;
    match what {
        Do::Confirm => {
            let mut args = json!({ "hanh_dong": "xac-nhan", "ma": [ma] });
            if lines.iter().any(|w| w.vi == DIFFERS || w.vi == NO_DATA) {
                return Err(t("phone.kho_moved").to_owned());
            }
            if !lines.iter().any(|w| offer(w).is_some()) {
                args["bang_chung"] = old.ok_or_else(|| t("kho.found_none").to_owned())?;
            }
            Ok(args)
        }
        Do::Choose { id, keep } => {
            let known = (lines.iter().flat_map(|w| &w.khac_nhau)).any(|c| json!(c.id) == **id)
                || lines
                    .iter()
                    .filter(|w| w.vi == NO_DATA)
                    .any(|w| !keep && answers(w).iter().any(|(b, _)| b.o.get("id") == Some(id)));
            known
                .then(|| json!({ "hanh_dong": "chon", "id": id, "giu": keep }))
                .ok_or_else(|| t("phone.kho_moved").to_owned())
        }
        Do::Fill {
            value,
            who,
            day,
            none,
        } => {
            let line = (lines.iter().find(|w| w.vi == NO_DATA))
                .ok_or_else(|| t("phone.kho_moved").to_owned())?;
            let sheets = line.bang == SHEETS;
            if *none && !sheets {
                return Err(t("phone.bad_ask").to_owned());
            }
            let typed = if *none {
                t("kho.fill_none")
            } else {
                value.trim()
            };
            let need = |what: &str| format!("{} {}.", t("kho.fill_need"), what.to_lowercase());
            if typed.is_empty() {
                return Err(need(t("phone.kho_value")));
            }
            // An answer taken as it is keeps the evidence it came with.
            let same = answers(line).into_iter().find(|(b, v)| {
                let of = |k: &str| b.o.get(k).map(text).unwrap_or_default();
                b.loai == "nguoi" && v == typed && of("nguoi") == who.trim() && of("ngay") == *day
            });
            if let Some(id) = same.and_then(|(b, _)| b.o.get("id").cloned()) {
                return Ok(json!({ "hanh_dong": "chon", "id": id, "giu": false }));
            }
            let of = |k: &str| match k {
                "nguoi" => who.trim().to_owned(),
                "ngay" => (*day).to_owned(),
                "tra_loi" => typed.to_owned(),
                _ => String::new(),
            };
            let proof =
                evidence("nguoi", of, false, None).map_err(|(key, fault)| match (key, fault) {
                    (_, Fault::Day) => t("kho.bc_bad_day").to_owned(),
                    ("nguoi", _) => need(t("kho.fill_who")),
                    _ => need(t("kho.bc_ngay")),
                })?;
            // What is no number goes as it is: the store says what is wrong with it.
            let v = match typed.replace(',', ".").parse::<f64>() {
                Ok(n) if !sheets => json!(n),
                _ => json!(typed),
            };
            let mut args = json!({ "hanh_dong": "dien", "ma": ma, "bang_chung": proof });
            args["gia_tri"] = json!({ cell(&line.bang): v });
            Ok(args)
        }
    }
}

/// Evidence whose source moved, made again from its own boxes, as the page fills them in.
fn again(proof: &Proof) -> Option<Value> {
    let b = (proof.bang_chung.iter())
        .find(|b| b.trang_thai != "cu" && (b.doi_nguon || b.chua_doi_chieu))?;
    let of = |k: &str| b.o.get(k).map(text).unwrap_or_default();
    let order = b.o.get("id_don").and_then(Value::as_i64);
    evidence(&b.loai, of, !of("tep").is_empty(), order).ok()
}

impl Store<'_> {
    fn ask(&self, queries: &[Value], change: Option<Value>) -> Result<Kho, String> {
        let none = || t("phone.kho_none").to_owned();
        let book = company::book(self.data_dir)?;
        let company = book.as_ref().and_then(|b| b.shown()).map(|c| c.ma.clone());
        let plugin = company::store_plugin(self.manager, book.as_ref()).ok_or_else(none)?;
        let info = self.manager.info(&plugin).ok_or_else(none)?;
        let tab = info.tabs.iter().find(|tab| is_kho_command(&tab.command));
        let job = Job {
            dir: self.manager.plugin_dir(&plugin),
            command: tab.ok_or_else(none)?.command.clone(),
            stdin: ask_stdin(queries, change.map(|args| (PROOF, args))),
            timeout: TIMEOUT,
            at: 0,
        };
        let screen = run_job(Some(self.manager), &plugin, company.as_deref(), &job)?;
        match screen.view.body {
            TabBody::Kho(k) => Ok(*k),
            _ => Err(t("kho.old_plugin").to_owned()),
        }
    }

    fn told(kho: Kho) -> Result<Map<String, Value>, String> {
        if let Some(why) = kho.loi {
            return Err(why);
        }
        kho.hoi.ok_or_else(|| t("kho.old_plugin").to_owned())
    }

    /// Behind the address may be another store now: the window asks the same before it draws.
    fn is_ours(&self) -> Result<(), String> {
        let book = company::book(self.data_dir)?;
        match book.as_ref().and_then(|b| b.shown()) {
            Some(c) => ahw_core::cong_ty::check(&self.ctx, self.data_dir, &c.ma).map(|_| ()),
            None => Ok(()),
        }
    }

    fn waits(&self) -> Result<Vec<Vec<Wait>>, String> {
        let mut all = Vec::new();
        loop {
            let a = json!({ "hanh_dong": "cho", "tim": "", "gioi_han": MOST, "tu": all.len() });
            let said = Self::told(self.ask(&[query("cho", PROOF, a)], None)?)?;
            let page: Waits = answer(&said, "cho").unwrap_or_default();
            let last = page.dong.is_empty();
            all.extend(page.dong);
            if last || all.len() as u64 >= page.tong {
                return Ok(grouped(all));
            }
        }
    }

    pub fn list(&self) -> Result<Value, String> {
        self.is_ours()?;
        let rows: Vec<Value> = self.waits()?.iter().map(|w| row_json(w)).collect();
        Ok(json!({ "dong": rows }))
    }

    /// A message of an order, by its number, for evidence that names it.
    pub fn message(&self, order: &str, at: i64) -> Result<Value, String> {
        let id: Value = serde_json::from_str(order).map_err(|_| t("phone.bad_ask").to_owned())?;
        let a = json!({ "hanh_dong": "xem", "id": id });
        let said = Self::told(self.ask(&[query("don", ORDERS, a)], None)?)?;
        let chat: Vec<Message> = (said.get("don"))
            .and_then(|d| serde_json::from_value(d["chat"].clone()).ok())
            .unwrap_or_default();
        let one = (chat.into_iter().enumerate())
            .find(|(i, m)| m.stt.unwrap_or(*i as i64) == at)
            .ok_or_else(|| t("phone.kho_no_message").to_owned())?;
        Ok(json!({ "nguoi": one.1.nguoi, "luc": one.1.luc, "chu": one.1.chu }))
    }

    /// What the store says it did: of a person without the right it takes only a proposal.
    fn write(&self, args: Value) -> Result<String, String> {
        let Who::Named(name) = company::who(self.manager) else {
            return Err(t("kho.who_sign_in").to_owned());
        };
        let kho = self.ask(&[], Some(signed(PROOF, args, &name)))?;
        let did = kho.xong.as_ref().map(|d| d.viec.clone());
        Self::told(kho)?;
        Ok(did.unwrap_or_default())
    }

    /// Writes one row, when it still says what the phone showed (`mark`).
    pub fn settle(&self, ma: &str, mark: &str, what: &Do) -> Result<String, String> {
        self.is_ours()?;
        let all = self.waits()?;
        let lines =
            (all.iter().find(|w| w[0].ma == ma)).ok_or_else(|| t("phone.kho_gone").to_owned())?;
        if row_json(lines)["dau"] != mark {
            return Err(t("phone.kho_moved").to_owned());
        }
        let old = if *what == Do::Confirm && lines.iter().any(|w| w.vi == MOVED) {
            let a = json!({ "hanh_dong": "xem", "ma": ma });
            let said = Self::told(self.ask(&[query("bc", PROOF, a)], None)?)?;
            answer::<Proof>(&said, "bc").as_ref().and_then(again)
        } else {
            None
        };
        self.write(change(lines, what, old)?)
    }

    /// Confirms these rows with the evidence they have; none is written when one of them changed.
    pub fn settle_all(&self, rows: &[(String, String)]) -> Result<String, String> {
        self.is_ours()?;
        let all = self.waits()?;
        let may = whole(&all.concat(), true).ids;
        let may: BTreeSet<&String> = may.iter().collect();
        for (ma, mark) in rows {
            let lines = all.iter().find(|w| w[0].ma == *ma);
            if !may.contains(ma) || lines.is_none_or(|w| row_json(w)["dau"] != *mark) {
                return Err(t("phone.kho_moved").to_owned());
            }
        }
        let mut did = Vec::new();
        for part in rows.chunks(AT_ONCE) {
            let ids: Vec<&String> = part.iter().map(|r| &r.0).collect();
            match self.write(json!({ "hanh_dong": "xac-nhan", "ma": ids })) {
                Ok(said) => did.push(said),
                Err(why) if did.is_empty() => return Err(why),
                // The rows of the parts before are written.
                Err(why) => {
                    let words = t("phone.kho_part").replace("{did}", &did.join("; "));
                    return Err(words.replace("{why}", &why));
                }
            }
        }
        Ok(did.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(v: Value) -> Wait {
        serde_json::from_value(v).unwrap()
    }

    fn empty(answers: Value) -> Vec<Wait> {
        vec![wait(json!({
            "ma": "KV-1", "bang": SHEETS, "nhan": "Khổ tấm", "dong": "THÉP · 2.3 · có sẵn",
            "vi": NO_DATA, "de_nghi": answers,
        }))]
    }

    fn fill<'a>(value: &'a str, who: &'a str, day: &'a str) -> Do<'a> {
        Do::Fill {
            value,
            who,
            day,
            none: false,
        }
    }

    #[test]
    fn the_reasons_of_a_row_are_one_row_and_its_mark_follows_what_it_says() {
        let line = |ma: &str, vi: &str| wait(json!({ "ma": ma, "bang": "be", "vi": vi }));
        let all = grouped(vec![line("a", "x"), line("b", "x"), line("a", "y")]);
        assert_eq!(all.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1]);
        let one = row_json(&all[0]);
        assert_eq!(one["ly_do"], json!(["x", "y"]));
        assert_eq!(one["kieu"], "xem", "nothing to confirm with");
        assert_ne!(one["dau"], row_json(&all[0][..1])["dau"]);
        assert_eq!(one["dau"], row_json(&all[0])["dau"]);
    }

    #[test]
    fn an_empty_row_is_filled_with_who_said_so() {
        let row = empty(json!([]));
        assert_eq!(row_json(&row)["kieu"], "dien");
        let args = change(&row, &fill("7x20; 5x10", " Ước ", "2027-01-01"), None).unwrap();
        assert_eq!(args["hanh_dong"], "dien");
        assert_eq!(args["gia_tri"], json!({ "kho": "7x20; 5x10" }));
        assert_eq!(args["bang_chung"]["nguoi"], "Ước");
        for bad in [
            fill("", "Ước", "2027-01-01"),
            fill("5x10", "", "2027-01-01"),
            fill("5x10", "Ước", "hôm nay"),
        ] {
            assert!(change(&row, &bad, None).is_err(), "{bad:?}");
        }
        let none = Do::Fill {
            value: "",
            who: "Ước",
            day: "2027-01-01",
            none: true,
        };
        let args = change(&row, &none, None).unwrap();
        assert_eq!(args["gia_tri"]["kho"], t("kho.fill_none"));
    }

    #[test]
    fn an_answer_taken_as_it_is_keeps_its_evidence() {
        let given = json!([{
            "id": 7, "loai": "nguoi", "nguoi": "Ước", "ngay": "2026-12-27",
            "gia_tri": { "kho": "5x10" }, "goi": "Ước, 27/12/2026",
        }]);
        let row = empty(given);
        let taken = change(&row, &fill("5x10", "Ước", "2026-12-27"), None).unwrap();
        assert_eq!(taken, json!({ "hanh_dong": "chon", "id": 7, "giu": false }));
        let other = change(&row, &fill("4x8", "Ước", "2026-12-27"), None).unwrap();
        assert_eq!(other["hanh_dong"], "dien");
    }

    #[test]
    fn two_that_disagree_are_chosen_and_never_confirmed() {
        let row = vec![wait(json!({
            "ma": "K-1", "bang": "be", "vi": DIFFERS,
            "khac_nhau": [{ "id": 3, "cot": "l", "dang_dung": 8.5, "bang_chung_ghi": 9 }],
        }))];
        let shown = row_json(&row);
        assert_eq!(shown["kieu"], "chon");
        assert_eq!(shown["chon"][0]["dang"], "8.5");
        assert!(change(&row, &Do::Confirm, None).is_err());
        let id = json!(3);
        let keep = change(
            &row,
            &Do::Choose {
                id: &id,
                keep: true,
            },
            None,
        )
        .unwrap();
        assert_eq!(keep, json!({ "hanh_dong": "chon", "id": 3, "giu": true }));
        let odd = json!(4);
        assert!(
            change(
                &row,
                &Do::Choose {
                    id: &odd,
                    keep: true
                },
                None
            )
            .is_err()
        );
    }

    #[test]
    fn a_row_without_evidence_is_not_confirmed() {
        let row = vec![wait(
            json!({ "ma": "T-1", "bang": "thuat_ngu", "vi": "Thiếu bằng chứng" }),
        )];
        assert!(change(&row, &Do::Confirm, None).is_err());
        let mut offered = row.clone();
        offered[0].de_nghi = vec![ProofLine {
            loai: "don".into(),
            ..ProofLine::default()
        }];
        assert_eq!(row_json(&offered)["kieu"], "xac_nhan");
        assert_eq!(row_json(&offered)["nhieu"], true);
        assert_eq!(row_json(&row)["nhieu"], false);
        let args = change(&offered, &Do::Confirm, None).unwrap();
        assert_eq!(args, json!({ "hanh_dong": "xac-nhan", "ma": ["T-1"] }));
    }
}
