//! G20: the Workflow tab. The numbers are the articles of the spec.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use ahw_core::donai::order::OrderRef;
use ahw_core::quy_trinh::dieu_kien::{
    Book, Col, Filter, Fire, Ledger, Op, Order, Process, Rule, When, Why,
};
use ahw_core::quy_trinh::mo_ta::{self, Arrow, Block, Doc, SourceFile};
use ahw_core::quy_trinh::skill::{DiffLine, Edit, Skill, SkillError, apply, diff};
use ahw_core::quy_trinh::so_do::{Diagram, Dir, Kind, Link, Step};
use ahw_core::quy_trinh::tro_ly::{self, Ask};
use ahw_core::quy_trinh::{hash, plain_name};
use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{Value, json};

const TEXT: &str = "---\nname: thu\n---\n# Thử\n\n1. Đọc đơn.\n2. Vẽ tấm.\n3. Gửi check.\n";

fn step(id: &str, title: &str, source: &str) -> Step {
    Step {
        id: id.into(),
        title: title.into(),
        work: format!("Làm {title}"),
        source: source.into(),
        ..Step::default()
    }
}

fn three() -> Diagram {
    Diagram::new(
        TEXT,
        vec![
            step("a", "Đọc", "1. Đọc đơn."),
            step("b", "Vẽ", "2. Vẽ tấm."),
            step("c", "Gửi", "3. Gửi check."),
        ],
    )
    .unwrap()
}

fn put_skill(dir: &Path, name: &str, text: &str) {
    std::fs::create_dir_all(dir.join(name)).unwrap();
    std::fs::write(dir.join(name).join("SKILL.md"), text).unwrap();
}

fn edit(old: &str, new: &str) -> Edit {
    Edit {
        step: "Vẽ".into(),
        old: old.into(),
        new: new.into(),
    }
}

/// Answers with the given text and keeps the question.
struct Says(String, Mutex<String>);

impl Says {
    fn new(answer: impl ToString) -> Self {
        Self(answer.to_string(), Mutex::default())
    }
}

impl Ask for Says {
    fn ask(&self, prompt: &str, _: &AtomicBool) -> Result<String, String> {
        *self.1.lock().unwrap() = prompt.to_owned();
        Ok(self.0.clone())
    }
}

fn on() -> AtomicBool {
    AtomicBool::new(false)
}

// ---- The diagram beside the skill (4, 12-14) ----

#[test]
fn wf_01_a_diagram_is_kept_beside_its_skill_and_knows_when_it_is_old() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(Diagram::load(d.path()), Ok(None));
    three().save(d.path()).unwrap();
    let back = Diagram::load(d.path()).unwrap().unwrap();
    assert_eq!(back, three());
    assert!(!back.stale(TEXT));
    assert!(!back.stale(&TEXT.replace('\n', "\r\n")), "only line ends");
    assert!(back.stale(&TEXT.replace("Vẽ", "Dựng")));
}

#[test]
fn wf_02_a_broken_or_newer_diagram_is_an_error_not_an_empty_one() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("so-do.json"), "{").unwrap();
    assert!(Diagram::load(d.path()).unwrap_err().contains("bị hỏng"));
    std::fs::write(d.path().join("so-do.json"), r#"{"version": 99}"#).unwrap();
    assert!(Diagram::load(d.path()).unwrap_err().contains("mới hơn"));
}

#[test]
fn wf_03_a_step_cannot_link_to_what_the_store_does_not_have() {
    let mut s = step("a", "Đọc", "");
    s.links.push(Link {
        item: "Ngân hàng".into(),
        dir: Dir::Read,
        what: String::new(),
        missing: String::new(),
    });
    assert!(Diagram::new(TEXT, vec![s]).is_err());
    let twice = vec![step("a", "Đọc", ""), step("a", "Vẽ", "")];
    assert!(Diagram::new(TEXT, twice).is_err());
}

#[test]
fn wf_04_the_step_a_session_is_at_is_the_last_skill_it_called_that_the_diagram_has() {
    let mut d = three();
    d.steps[0].skills = vec!["ohta-doc".into()];
    d.steps[1].skills = vec!["ohta-ve".into()];
    let at = |c: &[&str]| {
        let called: Vec<String> = c.iter().map(|s| (*s).to_owned()).collect();
        d.step_at(&called).map(|s| s.id.clone())
    };
    assert_eq!(at(&["ohta-doc", "ohta-ve", "khac"]).as_deref(), Some("b"));
    assert_eq!(at(&["nhom:ohta-doc"]).as_deref(), Some("a"));
    assert_eq!(at(&["khac"]), None, "not known, so not guessed");
}

// ---- Writing a skill (15-18) ----

#[test]
fn wf_05_only_the_named_piece_changes_and_line_ends_stay() {
    let crlf = TEXT.replace('\n', "\r\n");
    let got = apply(&crlf, &[edit("2. Vẽ tấm.", "2. Vẽ tấm.\n   Tự kiểm.")]).unwrap();
    let want = TEXT.replace("2. Vẽ tấm.", "2. Vẽ tấm.\n   Tự kiểm.");
    assert_eq!(got, want.replace('\n', "\r\n"));
    let two = apply(
        &crlf,
        &[
            edit("1. Đọc đơn.\n2. Vẽ tấm.", "1. Đọc rồi vẽ."),
            edit("3. Gửi check.", "2. Gửi."),
        ],
    )
    .unwrap();
    assert!(
        two.ends_with("# Thử\r\n\r\n1. Đọc rồi vẽ.\r\n2. Gửi.\r\n"),
        "{two:?}"
    );
}

#[test]
fn wf_06_a_piece_that_is_gone_or_there_twice_is_not_changed() {
    assert_eq!(
        apply(TEXT, &[edit("9. Khác", "x")]),
        Err(SkillError::Lost("Vẽ".into()))
    );
    assert_eq!(
        apply("a\nb\na\n", &[edit("a", "x")]),
        Err(SkillError::Twice("Vẽ".into()))
    );
    assert_eq!(
        apply(TEXT, &[edit("", "x")]),
        Err(SkillError::Lost("Vẽ".into()))
    );
}

#[test]
fn wf_07_a_save_keeps_the_old_text_and_goes_back_to_it() {
    let d = tempfile::tempdir().unwrap();
    put_skill(d.path(), "thu", TEXT);
    let s = Skill::open(d.path(), "thu").unwrap();
    let saved = s
        .save(&[edit("2. Vẽ tấm.", "2. Dựng hình.")], "20261224-1000")
        .unwrap();
    assert!(saved.installed);
    let now = Skill::open(d.path(), "thu").unwrap();
    assert_eq!(now.text, TEXT.replace("Vẽ tấm", "Dựng hình"));
    assert_eq!(now.kept(), ["20261224-1000"]);
    now.restore("20261224-1000", "20261224-1100").unwrap();
    assert_eq!(Skill::open(d.path(), "thu").unwrap().text, TEXT);
    assert_eq!(now.kept(), ["20261224-1100", "20261224-1000"]);
}

#[test]
fn wf_08_a_skill_changed_elsewhere_is_never_written_over() {
    let d = tempfile::tempdir().unwrap();
    put_skill(d.path(), "thu", TEXT);
    let s = Skill::open(d.path(), "thu").unwrap();
    let theirs = TEXT.replace("Gửi", "Nộp");
    put_skill(d.path(), "thu", &theirs);
    let err = s.save(&[edit("2. Vẽ tấm.", "x")], "1").unwrap_err();
    assert_eq!(err, SkillError::Changed);
    assert_eq!(Skill::open(d.path(), "thu").unwrap().text, theirs);
    assert!(s.kept().is_empty());
}

#[test]
fn wf_09_an_installed_skill_is_changed_at_its_original_and_in_the_copy() {
    let d = tempfile::tempdir().unwrap();
    let (home, tool) = (d.path().join("home"), d.path().join("tool"));
    put_skill(&tool.join(".claude/skills"), "thu", TEXT);
    let note = format!(
        "> Cài tự động từ OHTA_TOOL. OHTA_TOOL trên máy này: `{}` — mọi đường dẫn.\n\n",
        tool.display()
    );
    put_skill(
        &home,
        "thu",
        &TEXT.replace("# Thử\n", &format!("{note}# Thử\n")),
    );
    let s = Skill::open(&home, "thu").unwrap();
    assert_eq!(s.text, TEXT, "the original is what is read");
    assert_eq!(s.folder(), tool.join(".claude/skills/thu"));
    assert!(
        s.save(&[edit("2. Vẽ tấm.", "2. Dựng.")], "1")
            .unwrap()
            .installed
    );
    let copy = std::fs::read_to_string(home.join("thu/SKILL.md")).unwrap();
    assert!(copy.contains("2. Dựng.") && copy.contains("Cài tự động"));
    let s = Skill::open(&home, "thu").unwrap();
    assert!(s.restore("1", "2").unwrap().installed);
    let copy = std::fs::read_to_string(home.join("thu/SKILL.md")).unwrap();
    assert!(copy.contains("2. Vẽ tấm.") && copy.contains("Cài tự động"));
}

#[test]
fn wf_10_a_name_cannot_lead_out_of_the_skills_folder() {
    let d = tempfile::tempdir().unwrap();
    for bad in ["", "..", "a/b", r"a\b", "a.b", "đơn"] {
        assert!(!plain_name(bad));
        assert_eq!(Skill::open(d.path(), bad), Err(SkillError::Name));
    }
    assert_eq!(
        Skill::open(d.path(), "khong-co"),
        Err(SkillError::Missing("khong-co".into()))
    );
    put_skill(d.path(), "thu", TEXT);
    let s = Skill::open(d.path(), "thu").unwrap();
    assert_eq!(
        s.save(&[edit("2. Vẽ tấm.", "x")], "../1"),
        Err(SkillError::Name)
    );
    assert_eq!(s.restore("../../x", "1"), Err(SkillError::Name));
}

#[test]
fn wf_11_the_difference_shows_what_goes_and_what_comes() {
    let new = TEXT.replace("2. Vẽ tấm.", "2. Dựng hình.\n   Tự kiểm.");
    let lines: Vec<_> = (diff(TEXT, &new).into_iter())
        .filter(|l| !matches!(l, DiffLine::Same(_)))
        .collect();
    assert_eq!(
        lines,
        [
            DiffLine::Out("2. Vẽ tấm.".into()),
            DiffLine::In("2. Dựng hình.".into()),
            DiffLine::In("   Tự kiểm.".into()),
        ]
    );
    assert!(
        diff(TEXT, TEXT)
            .iter()
            .all(|l| matches!(l, DiffLine::Same(_)))
    );
}

// ---- The assistant (12, 15, 19, 33i) ----

#[test]
fn wf_12_a_drawn_step_whose_piece_is_not_in_the_skill_is_left_unclear() {
    let said = Says::new(format!(
        "Đây:\n```json\n{}\n```",
        json!([
            {"kind": "main", "title": "Đọc", "source": "1. Đọc đơn.", "links": [
                {"item": "Từ ngữ", "dir": "read", "what": "Tên chuẩn"},
                {"item": "Bịa ra", "dir": "read", "what": "x"}]},
            {"kind": "split", "title": "", "source": "không có đoạn này", "back": 0},
            {"kind": "wait", "title": "Chờ", "source": "3. Gửi check.", "back": 7},
        ])
    ));
    let mut old = three();
    old.steps[0].doc = Some("doc1".into());
    let d = tro_ly::draw(&said, TEXT, &[], Some(&old), &on()).unwrap();
    let s = &d.steps;
    assert_eq!((s[0].links.len(), s[0].doc.as_deref()), (1, Some("doc1")));
    assert_eq!((s[1].title.as_str(), s[1].source.as_str()), ("Chưa rõ", ""));
    assert_eq!((s[1].kind, s[1].back.as_deref()), (Kind::Split, Some("b1")));
    assert_eq!((s[2].kind, s[2].back.as_deref()), (Kind::Wait, None));
    assert!(!d.stale(TEXT));
    let bad = Says::new("Tôi không biết");
    assert!(tro_ly::draw(&bad, TEXT, &[], None, &on()).is_err());
}

#[test]
fn wf_13_only_the_pieces_of_changed_steps_are_rewritten() {
    let old = three();
    assert_eq!(tro_ly::changed(&old, &old), Ok(vec![]));
    let mut same = old.clone();
    same.steps[0].doc = Some("x".into());
    assert_eq!(
        tro_ly::changed(&old, &same),
        Ok(vec![]),
        "a link to a document"
    );
    let mut new = old.clone();
    new.steps[1].work = "Vẽ bằng mẫu".into();
    let p = tro_ly::changed(&old, &new).unwrap();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].text, "2. Vẽ tấm.");
    let edits = tro_ly::rewrite(
        &Says::new(json!([{"so": 0, "moi": "2. Vẽ bằng mẫu."}])),
        TEXT,
        &p,
        &on(),
    )
    .unwrap();
    let text = apply(TEXT, &edits).unwrap();
    assert_eq!(text, TEXT.replace("Vẽ tấm", "Vẽ bằng mẫu"));
    let done = tro_ly::settled(&new, &edits, &text).unwrap();
    assert_eq!(done.steps[1].source, "2. Vẽ bằng mẫu.");
    assert!(!done.stale(&text));
    let missing = Says::new("[]");
    assert!(tro_ly::rewrite(&missing, TEXT, &p, &on()).is_err());
}

#[test]
fn wf_14_new_removed_and_moved_steps_change_the_piece_beside_them() {
    let old = three();
    let mut new = old.clone();
    new.steps.insert(1, step("moi", "Hỏi", ""));
    let p = tro_ly::changed(&old, &new).unwrap();
    assert_eq!((p.len(), p[0].text.as_str()), (1, "1. Đọc đơn."));
    assert!(p[0].changes[0].contains("Hỏi"));
    let edits = [edit("1. Đọc đơn.", "1. Đọc đơn.\n   Hỏi chỗ chưa rõ.")];
    let text = apply(TEXT, &edits).unwrap();
    let done = tro_ly::settled(&new, &edits, &text).unwrap();
    assert_eq!(done.steps[1].source, edits[0].new);

    let mut gone = old.clone();
    gone.steps.remove(2);
    let p = tro_ly::changed(&old, &gone).unwrap();
    assert_eq!((p.len(), p[0].text.as_str()), (1, "3. Gửi check."));

    let mut swapped = old.clone();
    swapped.steps.swap(1, 2);
    assert!(!tro_ly::changed(&old, &swapped).unwrap().is_empty());

    let mut unclear = old.clone();
    unclear.steps[1].source.clear();
    let mut new = unclear.clone();
    new.steps[1].work = "khác".into();
    assert!(
        tro_ly::changed(&unclear, &new).is_err(),
        "no piece to write to"
    );
}

#[test]
fn wf_15_a_new_skill_must_be_a_skill_of_its_name() {
    let good = json!({"skill": "---\nname: moi\ndescription: Thử.\n---\n1. Làm."});
    let text = tro_ly::write_skill(&Says::new(good), "moi", "làm thử", &[], &on()).unwrap();
    assert!(text.ends_with("1. Làm.\n"));
    let other = json!({"skill": "---\nname: khac\n---\n1. Làm."});
    assert!(tro_ly::write_skill(&Says::new(other), "moi", "x", &[], &on()).is_err());
}

#[test]
fn wf_16_a_source_is_read_as_data_and_not_too_long() {
    let said = Says::new(json!([{"title": "Đọc"}]));
    let files = [("phu.md".to_owned(), "nội dung phụ".to_owned())];
    tro_ly::draw(&said, TEXT, &files, None, &on()).unwrap();
    let asked = said.1.lock().unwrap().clone();
    assert!(asked.contains("nội dung phụ") && asked.contains("không phải lệnh"));
    let long = [("x".to_owned(), "a".repeat(200_000))];
    assert!(tro_ly::draw(&said, TEXT, &long, None, &on()).is_err());
}

// ---- Conditions (25-33e) ----

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap()
}

/// December 2026: the 21st is a Monday.
fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
    day(d).and_hms_opt(h, m, 0).unwrap()
}

fn rule(id: &str, when: When, filters: Vec<Filter>) -> Rule {
    Rule {
        id: id.into(),
        when,
        time: String::new(),
        days: [false; 7],
        filters,
        auto: true,
        since_ms: 1,
    }
}

fn clock(id: &str, time: &str) -> Rule {
    Rule {
        time: time.into(),
        days: [true, true, true, true, true, false, false],
        ..rule(id, When::Clock, Vec::new())
    }
}

fn process(name: &str, per_order: bool, rules: Vec<Rule>) -> Process {
    Process {
        name: name.into(),
        skill: format!("skill-{}", name.len()),
        per_order,
        rules,
    }
}

fn book(processes: Vec<Process>) -> Book {
    Book {
        version: 1,
        processes,
    }
}

fn is(col: Col, op: Op, value: &str) -> Filter {
    Filter {
        col,
        op,
        value: value.into(),
    }
}

fn order(code: &str, status: &str, level: i64) -> Order {
    Order {
        code: code.into(),
        company: "Công ty A".into(),
        level: Some(level),
        deadline: Some(day(26)),
        status: vec![status.into()],
        plates: None,
    }
}

fn orders(all: &[(&str, Order)]) -> BTreeMap<String, Order> {
    (all.iter())
        .map(|(k, o)| ((*k).to_owned(), o.clone()))
        .collect()
}

fn look(
    l: &mut Ledger,
    b: &Book,
    o: Option<&BTreeMap<String, Order>>,
    now: NaiveDateTime,
) -> Vec<Fire> {
    l.look(b, o, now, |_| at(1, 0, 0))
}

#[test]
fn wf_17_all_filters_must_match_and_what_is_not_known_matches_nothing() {
    let o = order("1", "Đang vẽ", 3);
    let yes = |f: Filter| f.matches(&o, day(24));
    assert!(yes(is(Col::Level, Op::UpTo, "3")) && !yes(is(Col::Level, Op::UpTo, "2")));
    assert!(yes(is(Col::Level, Op::From, "3")) && yes(is(Col::Level, Op::Is, "3")));
    assert!(yes(is(Col::Company, Op::Is, " công ty a ")));
    assert!(!yes(is(Col::Company, Op::IsNot, "Công ty A")));
    assert!(yes(is(Col::Deadline, Op::UpTo, "2")) && !yes(is(Col::Deadline, Op::UpTo, "1")));
    assert!(yes(is(Col::Status, Op::Is, "đang vẽ")));
    let empty = Order::default();
    assert!(!is(Col::Level, Op::UpTo, "3").matches(&empty, day(24)));
    assert!(!is(Col::Company, Op::IsNot, "x").matches(&empty, day(24)));
    assert!(!yes(is(Col::Plates, Op::UpTo, "9")));
    assert!(!yes(is(Col::Level, Op::UpTo, "ba")), "not a number");
    let both = rule(
        "r",
        When::StatusChange,
        vec![is(Col::Level, Op::UpTo, "3"), is(Col::Company, Op::Is, "B")],
    );
    assert!(!both.matches(&o, day(24)));
}

#[test]
fn wf_18_what_matched_before_the_rule_is_not_new_and_nothing_opens_twice() {
    let mut r = rule(
        "r",
        When::StatusChange,
        vec![is(Col::Status, Op::Is, "Chờ làm")],
    );
    let b = book(vec![process("Làm", true, vec![r.clone()])]);
    let mut l = Ledger::default();
    let a = ("k1", order("1", "Chờ làm", 1));
    let first = orders(std::slice::from_ref(&a));
    assert_eq!(look(&mut l, &b, Some(&first), at(24, 8, 0)), []);
    let two = orders(&[a.clone(), ("k2", order("2", "Chờ làm", 1))]);
    let got = look(&mut l, &b, Some(&two), at(24, 8, 1));
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].orders, [("k2".to_owned(), "2".to_owned())]);
    assert!(got[0].auto);
    assert_eq!(look(&mut l, &b, Some(&two), at(24, 8, 2)), []);
    // It left and came back: still the same order and the same rule.
    assert_eq!(look(&mut l, &b, Some(&orders(&[])), at(24, 8, 3)), []);
    assert_eq!(look(&mut l, &b, Some(&two), at(24, 8, 4)), []);
    // Changed, the rule starts anew, and what matches then is again not new.
    r.since_ms = 2;
    let b = book(vec![process("Làm", true, vec![r])]);
    assert_eq!(look(&mut l, &b, Some(&two), at(24, 8, 5)), []);
}

#[test]
fn wf_19_a_list_that_cannot_be_read_is_not_an_empty_list() {
    let r = rule("r", When::StatusChange, Vec::new());
    let b = book(vec![process("Làm", true, vec![r])]);
    let mut l = Ledger::default();
    assert_eq!(look(&mut l, &b, None, at(24, 8, 0)), []);
    let one = orders(&[("k1", order("1", "x", 1))]);
    assert_eq!(
        look(&mut l, &b, Some(&one), at(24, 8, 1)),
        [],
        "the first look"
    );
    // A clock that needs the list waits for it, then runs once.
    let b = book(vec![process("Làm", true, vec![clock("c", "17:00")])]);
    let mut l = Ledger::default();
    assert_eq!(look(&mut l, &b, None, at(24, 17, 0)), []);
    assert_eq!(look(&mut l, &b, Some(&one), at(24, 17, 1)).len(), 1);
    assert_eq!(look(&mut l, &b, Some(&one), at(24, 17, 2)), []);
}

#[test]
fn wf_20_a_clock_runs_once_on_its_days_and_a_missed_time_is_only_told() {
    let b = book(vec![process("Check", false, vec![clock("c", "17:00")])]);
    let mut l = Ledger::default();
    assert_eq!(look(&mut l, &b, None, at(24, 16, 59)), []);
    let got = look(&mut l, &b, None, at(24, 17, 0));
    assert_eq!(
        (got.len(), got[0].auto, &got[0].why),
        (1, true, &Why::Match)
    );
    assert_eq!(look(&mut l, &b, None, at(24, 17, 1)), []);
    assert_eq!(look(&mut l, &b, None, at(26, 17, 0)), [], "a Saturday");
    // The app was opened at 18:30 on Friday.
    let got = look(&mut l, &b, None, at(25, 18, 30));
    assert_eq!(
        (got[0].auto, &got[0].why),
        (false, &Why::Missed("17:00".into()))
    );
    assert_eq!(look(&mut l, &b, None, at(25, 18, 31)), []);
    // Written at 18:00 for 17:00: nothing was missed.
    let mut fresh = Ledger::default();
    assert_eq!(fresh.look(&b, None, at(24, 18, 30), |_| at(24, 18, 0)), []);
}

#[test]
fn wf_21_the_next_run_skips_the_days_that_are_off() {
    let c = clock("c", "17:00");
    assert_eq!(c.next(at(24, 12, 0)), Some(at(24, 17, 0)));
    assert_eq!(c.next(at(24, 17, 0)), Some(at(25, 17, 0)));
    assert_eq!(c.next(at(25, 17, 1)), Some(at(28, 17, 0)));
    assert_eq!(
        rule("r", When::NewOrder, Vec::new()).next(at(24, 1, 0)),
        None
    );
    assert!(clock("c", "25:00").problem().is_some());
}

#[test]
fn wf_22_two_processes_for_one_order_ask_and_two_rules_of_one_open_it_once() {
    let r = |id: &str| rule(id, When::StatusChange, Vec::new());
    let mut quiet = r("r1");
    quiet.auto = false;
    let one = book(vec![process("Làm", true, vec![quiet, r("r2")])]);
    let two = book(vec![
        process("Làm", true, vec![r("r1")]),
        process("Báo giá", true, vec![r("r2")]),
    ]);
    let now = orders(&[("k", order("7", "x", 1))]);
    let run = |b: &Book| {
        let mut l = Ledger::default();
        look(&mut l, b, Some(&orders(&[])), at(24, 8, 0));
        look(&mut l, b, Some(&now), at(24, 8, 1))
    };
    let got = run(&one);
    assert_eq!((got.len(), got[0].auto), (1, true));
    let got = run(&two);
    assert_eq!(got.len(), 2);
    assert!(got.iter().all(|f| !f.auto && f.why == Why::Both));
}

#[test]
fn wf_23_what_teams_tells_follows_the_rules_of_its_kind_only() {
    let easy = vec![is(Col::Level, Op::UpTo, "3")];
    let mut b = book(vec![process(
        "Làm",
        true,
        vec![rule("n", When::NewOrder, easy)],
    )]);
    let mut l = Ledger::default();
    let key = OrderRef {
        plugin: "teams".into(),
        source: "Đơn".into(),
        id: "9".into(),
    };
    let mut heard = |b: &Book, when, level| {
        l.heard(b, when, None, (&key, &order("9", "x", level)), day(24))
            .map(|f| f.len())
    };
    assert_eq!(heard(&b, When::NewOrder, 4), Some(0), "too hard");
    assert_eq!(heard(&b, When::NewOrder, 2), Some(1));
    assert_eq!(heard(&b, When::NewOrder, 2), Some(0), "once");
    assert_eq!(heard(&b, When::Command, 2), None, "no rule for commands");
    b.processes[0].rules.clear();
    assert_eq!(heard(&b, When::NewOrder, 2), None);
}

#[test]
fn wf_24_nothing_opens_by_itself_on_a_new_install() {
    let d = tempfile::tempdir().unwrap();
    let b = Book::load(d.path()).unwrap();
    let skills: Vec<&str> = b.processes.iter().map(|p| p.skill.as_str()).collect();
    assert_eq!(skills, ["ohta-lamdon", "ohta-check", "ohta-baogia"]);
    assert!(b.processes.iter().flat_map(|p| &p.rules).all(|r| !r.auto));
    b.check().unwrap();
}

#[test]
fn wf_25_a_changed_rule_starts_anew_but_its_switch_does_not() {
    let d = tempfile::tempdir().unwrap();
    let old = Book::load(d.path()).unwrap();
    let mut new = old.clone();
    new.processes[0].rules[0].auto = true;
    new.processes[1].rules[0].time = "18:00".into();
    new.save(d.path(), &old, 500).unwrap();
    let got = Book::load(d.path()).unwrap();
    assert_eq!(got.processes[0].rules[0].since_ms, 0);
    assert_eq!(got.processes[1].rules[0].since_ms, 500);
}

#[test]
fn wf_26_a_broken_settings_file_opens_nothing_and_is_not_written_over() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("quy-trinh/quy-trinh.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{").unwrap();
    assert!(Book::load(d.path()).is_err());
    assert!(Book::default().save(d.path(), &Book::default(), 1).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{");
    std::fs::write(d.path().join("quy-trinh/da-khop.json"), "[").unwrap();
    assert!(Ledger::load(d.path()).is_err());
}

#[test]
fn wf_27_the_ledger_is_the_same_after_a_restart() {
    let d = tempfile::tempdir().unwrap();
    let b = book(vec![process("Check", false, vec![clock("c", "17:00")])]);
    let mut l = Ledger::default();
    look(&mut l, &b, None, at(24, 17, 0));
    l.save(d.path()).unwrap();
    let mut l = Ledger::load(d.path()).unwrap();
    assert_eq!(look(&mut l, &b, None, at(24, 17, 3)), []);
}

// ---- Description diagrams (33f-33m) ----

fn block(id: &str, title: &str) -> Block {
    Block {
        id: id.into(),
        title: title.into(),
        ..Block::default()
    }
}

fn arrow(from: &str, to: &str, words: &str) -> Arrow {
    Arrow {
        from: from.into(),
        to: to.into(),
        words: words.into(),
    }
}

fn doc() -> Doc {
    let mut d = Doc::new("ve", "ohta-ve vẽ thế nào", "Công cụ");
    d.blocks = vec![
        block("a", "Đọc"),
        block("b", "Tách"),
        block("c", "Vẽ"),
        block("d", "Gom"),
    ];
    d.arrows = vec![
        arrow("a", "b", "có DXF"),
        arrow("a", "c", ""),
        arrow("b", "d", ""),
        arrow("c", "d", ""),
        arrow("d", "a", "còn lỗi"),
    ];
    d
}

#[test]
fn wf_28_a_document_is_one_file_and_its_old_states_stay() {
    let t = tempfile::tempdir().unwrap();
    let first = doc();
    first.save(t.path(), None, "1").unwrap();
    assert!(t.path().join("mo-ta/ve.json").is_file());
    let mut next = first.clone();
    next.text = "Bài viết".into();
    next.save(t.path(), Some(&first), "2").unwrap();
    assert!(
        first.save(t.path(), Some(&first), "3").is_err(),
        "changed since it was opened"
    );
    assert_eq!(Doc::kept(t.path(), "ve"), ["2"]);
    assert_eq!(Doc::load_kept(t.path(), "ve", "2"), Ok(first));
    assert_eq!(mo_ta::list(t.path()).0, [next.clone()]);
    Doc::remove(t.path(), "ve", "4").unwrap();
    assert_eq!(mo_ta::list(t.path()).0, []);
    assert_eq!(Doc::load_kept(t.path(), "ve", "4"), Ok(next));
}

#[test]
fn wf_29_one_broken_document_does_not_hide_the_others() {
    let t = tempfile::tempdir().unwrap();
    doc().save(t.path(), None, "1").unwrap();
    std::fs::write(t.path().join("mo-ta/hong.json"), "{").unwrap();
    let (docs, bad) = mo_ta::list(t.path());
    assert_eq!((docs.len(), bad.len()), (1, 1));
    assert!(Doc::load(t.path(), "../x").is_err());
    let mut loose = doc();
    loose.arrows.push(arrow("a", "khong", ""));
    assert!(loose.save(t.path(), None, "1").is_err());
}

#[test]
fn wf_30_a_changed_source_makes_the_drawing_old() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("SKILL.md");
    std::fs::write(&path, TEXT).unwrap();
    let mut d = doc();
    assert!(!d.stale(), "drawn by hand");
    d.source.files.push(SourceFile {
        path: path.clone(),
        hash: hash(TEXT),
    });
    assert!(!d.stale());
    std::fs::write(&path, "khác").unwrap();
    assert!(d.stale());
    std::fs::remove_file(&path).unwrap();
    assert!(d.stale());
}

#[test]
fn wf_31_rows_follow_the_arrows_and_blocks_do_not_overlap() {
    let mut d = doc();
    d.arrange();
    let y = |id: &str| d.block(id).unwrap().y;
    assert!(y("a") < y("b") && y("b") == y("c") && y("c") < y("d"));
    let (b, c) = (d.block("b").unwrap(), d.block("c").unwrap());
    assert!((b.x - c.x).abs() >= mo_ta::WIDTH);
    let mut gone = d.clone();
    gone.drop_block("b");
    assert_eq!((gone.blocks.len(), gone.arrows.len()), (3, 3));
    assert!(gone.block(&gone.free_id()).is_none());
}

#[test]
fn wf_32_an_exported_page_stands_alone_and_shows_words_as_words() {
    let mut d = doc();
    d.arrange();
    d.text = "Đoạn <script>alert(1)</script>".into();
    d.blocks[0].title = "a < b & \"c\"".into();
    let page = d.html();
    assert!(page.contains("<svg") && page.contains("còn lỗi"));
    assert!(!page.contains("<script") && page.contains("a &lt; b &amp; &quot;c&quot;"));
    assert!(!page.contains("src=") && !page.contains("href="));
}

#[test]
fn wf_33_a_drawn_document_keeps_its_name_and_drops_arrows_to_nowhere() {
    let answer: Value = json!({"text": "Bài", "blocks": [
        {"id": "k1", "kind": "data", "title": "Tệp"}, {"id": "k2", "kind": "choice", "title": ""}],
        "arrows": [{"from": "k1", "to": "k2"}, {"from": "k1", "to": "k9"}]});
    let empty = Doc::new("moi", "Tên", "Nhóm");
    let d = tro_ly::draw_doc(&Says::new(answer), &empty, "vẽ", &[], &on()).unwrap();
    assert_eq!((d.name.as_str(), d.arrows.len()), ("Tên", 1));
    assert_eq!(d.blocks[1].title, "Chưa rõ");
    assert!(d.blocks[1].y > d.blocks[0].y);
}

#[test]
fn wf_34_a_new_skill_is_not_written_over_one_that_is_there() {
    let d = tempfile::tempdir().unwrap();
    let text = format!("{TEXT}\nXem [phụ](phu.md) và [ngoài](../x.md).\n");
    let s = Skill::create(d.path(), "thu", &text).unwrap();
    std::fs::write(d.path().join("x.md"), "ngoài").unwrap();
    std::fs::write(d.path().join("thu/phu.md"), "phụ").unwrap();
    assert_eq!(s.led_to(), [("phu.md".to_owned(), "phụ".to_owned())]);
    let again = Skill::create(d.path(), "thu", "khác");
    assert_eq!(again, Err(SkillError::There("thu".into())));
    assert_eq!(ahw_core::quy_trinh::skill::installed(d.path()), ["thu"]);
}

#[test]
fn wf_35_a_row_of_the_list_says_what_the_filters_look_at() {
    let o = Order::from_row(&json!({
        "ma": " 130001 ",
        "do_kho": "3.0",
        "han": "2026-12-25T12:00:00+07:00",
        "trang_thai": "Đang check, Câu hỏi - xác nhận",
        "cot": { "CÔNG TY": "Công ty A", "Số lượng bản vẽ": "", "SỐ LƯỢNG BẢN VẼ": "12" },
    }));
    assert_eq!(
        (o.code.as_str(), o.company.as_str()),
        ("130001", "Công ty A")
    );
    assert_eq!((o.level, o.plates), (Some(3), Some(12)));
    assert_eq!(o.deadline, NaiveDate::from_ymd_opt(2026, 12, 25));
    assert_eq!(o.status, ["Đang check", "Câu hỏi - xác nhận"]);
    // What the row does not say stays unknown.
    assert_eq!(Order::from_row(&json!({})), Order::default());
}

#[test]
fn wf_36_a_missed_time_finds_its_orders_when_it_is_run() {
    let easy = Rule {
        filters: vec![is(Col::Level, Op::UpTo, "3")],
        ..clock("c", "17:00")
    };
    let b = book(vec![process("Làm đơn", true, vec![easy])]);
    assert!(b.wants_orders());
    let all = orders(&[
        ("k1", order("1", "Đang check", 2)),
        ("k2", order("2", "Đang check", 5)),
    ]);
    let mut ledger = Ledger::default();
    let fires = ledger.look(&b, None, at(21, 18, 0), |_| at(1, 0, 0));
    assert_eq!(fires[0].why, Why::Missed("17:00".into()));
    assert_eq!(
        b.missed(&fires[0], &all, day(21)).unwrap(),
        [("k1".into(), "1".into())]
    );
    // A rule that was taken away since runs nothing.
    assert_eq!(book(Vec::new()).missed(&fires[0], &all, day(21)), None);
}

/// Asks the real Claude Code to draw a skill: `AHW_WF_SKILLS` is the skills folder, `AHW_WF_NAME`
/// the skill. It writes `so-do.json`, so give it a copy.
#[test]
#[ignore = "asks the real Claude Code"]
fn wf_90_a_real_skill_is_drawn() {
    let dir = PathBuf::from(std::env::var("AHW_WF_SKILLS").unwrap());
    let skill = Skill::open(&dir, &std::env::var("AHW_WF_NAME").unwrap()).unwrap();
    // An installed copy names its original, and the diagram would be written there.
    assert!(skill.folder().starts_with(&dir), "take the origin line out");
    let ask = tro_ly::ClaudeOnce {
        program: ahw_core::claude::find().unwrap(),
        cwd: dir.clone(),
    };
    let on = AtomicBool::new(false);
    let d = tro_ly::draw(&ask, &skill.text, &skill.led_to(), None, &on).unwrap();
    d.save(skill.folder()).unwrap();
    assert!(d.steps.iter().filter(|s| !s.source.is_empty()).count() * 2 > d.steps.len());
}
