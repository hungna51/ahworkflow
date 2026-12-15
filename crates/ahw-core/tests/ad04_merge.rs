//! G5d2 M2: the three-way merge (AD-04 to AD-12).
//! See `docs/specs/G5-khung-plugin-tro-ly/g5d2-tests.md`.

use ahw_core::assistant::merge::{BlockedBy, Key, Winner, Writer, merge};
use ahw_core::change::Edit;
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::model::Workflow;
use ahw_core::registry::register_builtins;
use ahw_core::store::Queue;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

fn blk(id: &str) -> Value {
    json!({"id": id, "kind": "process",
        "inputs": [{"name": "in", "type": "text"}],
        "outputs": [{"name": "out", "type": "text"}],
        "config": {}})
}

fn wf(blocks: &[Value], wires: &[(&str, &str)]) -> Workflow {
    let wires: Vec<Value> = wires
        .iter()
        .map(|(a, b)| json!({"from": a, "to": b}))
        .collect();
    serde_json::from_value(json!({"schema_version": 1, "name": "W", "revision": 3,
        "blocks": blocks, "wires": wires}))
    .unwrap()
}

fn with_cfg(id: &str, cfg: Value) -> Value {
    let mut b = blk(id);
    b["config"] = cfg;
    b
}

fn user(_: &Key) -> Writer {
    Writer::User
}

fn chat(_: &Key) -> Writer {
    Writer::Chat("c2".into())
}

fn ids(w: &Workflow) -> Vec<&str> {
    w.blocks.iter().map(|b| b.id.as_str()).collect()
}

fn run(
    base: &Workflow,
    live: &Workflow,
    draft: &Workflow,
    who: &dyn Fn(&Key) -> Writer,
) -> Result<ahw_core::assistant::merge::Merged, ahw_core::assistant::merge::Blocked> {
    merge(base, live, draft, who, &PortTypes::default(), None)
}

#[test]
fn ad04_both_sides_add_a_block_and_a_wire_and_both_stay() {
    let base = wf(&[blk("x"), blk("y")], &[]);
    let live = wf(&[blk("x"), blk("y"), blk("b")], &[("x.out", "b.in")]);
    let draft = wf(&[blk("x"), blk("y"), blk("a")], &[("y.out", "a.in")]);
    let m = run(&base, &live, &draft, &user).unwrap();
    assert_eq!(ids(&m.result), ["x", "y", "a", "b"]);
    assert_eq!(m.result.wires.len(), 2);
    assert!(m.conflicts.is_empty());
    assert_eq!(m.n_changes, 2, "block a and its wire");
    let again = run(&base, &live, &draft, &user).unwrap();
    assert_eq!(m, again, "a pure function");
}

#[test]
fn ad05_same_config_key_changed_by_another_chat_the_draft_wins() {
    let base = wf(&[with_cfg("x", json!({"k": 1, "o": 1}))], &[]);
    let live = wf(&[with_cfg("x", json!({"k": 2, "o": 1}))], &[]);
    let draft = wf(&[with_cfg("x", json!({"k": 3, "o": 1}))], &[]);
    let m = run(&base, &live, &draft, &chat).unwrap();
    assert_eq!(m.result.blocks[0].config, json!({"k": 3, "o": 1}));
    assert_eq!(m.conflicts.len(), 1);
    let c = &m.conflicts[0];
    assert_eq!(c.key, Key::Cfg("x".into(), "k".into()));
    assert_eq!(
        (c.live.clone(), c.draft.clone()),
        (Some(json!(2)), Some(json!(3)))
    );
    assert_eq!((c.winner, c.loser()), (Winner::Draft, Winner::Live));
    assert_eq!(c.live_writer, Writer::Chat("c2".into()));
}

#[test]
fn ad06_the_users_edit_stays_and_the_same_value_is_no_conflict() {
    let base = wf(&[with_cfg("x", json!({"k": 1}))], &[]);
    let live = wf(&[with_cfg("x", json!({"k": 2}))], &[]);
    let draft = wf(&[with_cfg("x", json!({"k": 3}))], &[]);
    // An empty writers table answers `User`, as the hub does after a restart.
    let m = run(&base, &live, &draft, &user).unwrap();
    assert_eq!(m.result.blocks[0].config, json!({"k": 2}));
    assert_eq!(m.conflicts.len(), 1);
    assert_eq!(m.conflicts[0].winner, Winner::Live);
    assert_eq!(m.conflicts[0].draft, Some(json!(3)));

    let same = wf(&[with_cfg("x", json!({"k": 2}))], &[]);
    let m = run(&base, &live, &same, &user).unwrap();
    assert!(m.conflicts.is_empty());
    assert!(m.edits.is_empty(), "nothing to do");

    // Position, title, wire colour, name and description follow the same rule.
    let mut b = wf(&[blk("x"), blk("y")], &[("x.out", "y.in")]);
    let (mut l, mut d) = (b.clone(), b.clone());
    l.blocks[0].position.x = 10.0;
    d.blocks[0].position.x = 20.0;
    l.blocks[0].title = "L".into();
    d.blocks[0].title = "D".into();
    l.wires[0].color = "red".into();
    d.wires[0].color = "blue".into();
    l.name = "NL".into();
    d.name = "ND".into();
    l.description = "dl".into();
    d.description = "dd".into();
    let m = run(&b, &l, &d, &user).unwrap();
    assert_eq!(m.conflicts.len(), 5);
    assert!(m.conflicts.iter().all(|c| c.winner == Winner::Live));
    assert_eq!(
        m.result,
        Workflow {
            revision: l.revision,
            ..l.clone()
        }
    );
    b.revision = 3;
}

#[test]
fn ad07_delete_against_edit() {
    let base = wf(&[blk("x"), blk("y")], &[("x.out", "y.in")]);
    let mut edited = base.clone();
    edited.blocks[1].title = "đổi".into();
    let draft = wf(&[blk("x")], &[]);
    // (1) the user edited it: the block and its wire stay.
    let m = run(&base, &edited, &draft, &user).unwrap();
    assert_eq!(ids(&m.result), ["x", "y"]);
    assert_eq!(m.result.wires.len(), 1);
    assert_eq!(m.conflicts.len(), 1);
    assert_eq!(
        (m.conflicts[0].key.clone(), m.conflicts[0].winner),
        (Key::Block("y".into()), Winner::Live)
    );
    // (2) another chat edited it: the removal wins, the wire goes too.
    let m = run(&base, &edited, &draft, &chat).unwrap();
    assert_eq!(ids(&m.result), ["x"]);
    assert!(m.result.wires.is_empty());
    assert_eq!(m.conflicts[0].winner, Winner::Draft);
    // (3) the live workflow removed it and the draft edited or wired it: blocked.
    let gone = wf(&[blk("x")], &[]);
    let mut touched = base.clone();
    touched.blocks[1].title = "nháp".into();
    let e = run(&base, &gone, &touched, &user).unwrap_err();
    assert_eq!(e.by, BlockedBy::Removed);
    assert!(e.reason.contains("`y`"), "{e}");
    let wired = wf(
        &[blk("x"), blk("y"), blk("z")],
        &[("x.out", "y.in"), ("z.out", "y.in")],
    );
    let e = run(&base, &gone, &wired, &user).unwrap_err();
    assert_eq!(e.by, BlockedBy::Removed);
}

#[test]
fn ad08_a_clashing_new_id_is_renamed_with_its_wires() {
    let base = wf(&[blk("x")], &[]);
    let live = wf(
        &[blk("x"), with_cfg("ai2", json!({"v": "live"}))],
        &[("x.out", "ai2.in")],
    );
    let draft = wf(
        &[blk("x"), with_cfg("ai2", json!({"v": "draft"}))],
        &[("ai2.out", "x.in")],
    );
    let m = run(&base, &live, &draft, &user).unwrap();
    assert_eq!(m.renamed, [("ai2".to_owned(), "ai3".to_owned())]);
    assert_eq!(ids(&m.result), ["x", "ai3", "ai2"]);
    let get = |id: &str| {
        m.result
            .blocks
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .config
            .clone()
    };
    assert_eq!(
        (get("ai2"), get("ai3")),
        (json!({"v": "live"}), json!({"v": "draft"}))
    );
    let wires: Vec<(&str, &str)> = m
        .result
        .wires
        .iter()
        .map(|w| (w.from.as_str(), w.to.as_str()))
        .collect();
    assert!(
        wires.contains(&("x.out", "ai2.in")),
        "the live wire is whole"
    );
    assert!(
        wires.contains(&("ai3.out", "x.in")),
        "the draft wire follows the new id"
    );
    // Identical blocks on both sides are one block.
    let same = wf(&[blk("x"), with_cfg("ai2", json!({"v": "live"}))], &[]);
    let m = run(&base, &live, &same, &user).unwrap();
    assert!(m.renamed.is_empty());
    assert_eq!(ids(&m.result), ["x", "ai2"]);
}

#[test]
fn ad09_a_config_is_merged_per_key() {
    let base = wf(&[with_cfg("x", json!({"a": 1, "b": 1}))], &[]);
    // A changes key a; B replaces the whole config but keeps a.
    let a = wf(&[with_cfg("x", json!({"a": 2, "b": 1}))], &[]);
    let b = wf(&[with_cfg("x", json!({"a": 1, "c": 9}))], &[]);
    let m = run(&base, &a, &b, &chat).unwrap();
    assert_eq!(m.result.blocks[0].config, json!({"a": 2, "c": 9}));
    assert!(m.conflicts.is_empty());
    // B replaces it and changes a too: a conflicts.
    let b2 = wf(&[with_cfg("x", json!({"a": 5, "c": 9}))], &[]);
    let m = run(&base, &a, &b2, &chat).unwrap();
    assert_eq!(m.conflicts.len(), 1);
    assert_eq!(m.conflicts[0].key, Key::Cfg("x".into(), "a".into()));
    // A key removed on one side and edited on the other is a conflict.
    let removed = wf(&[with_cfg("x", json!({"b": 1}))], &[]);
    let m = run(&base, &a, &removed, &user).unwrap();
    assert_eq!(m.conflicts.len(), 1);
    assert_eq!(m.result.blocks[0].config, json!({"a": 2, "b": 1}));
    // A config that is not an object is one key.
    let arr = wf(&[with_cfg("x", json!([1]))], &[]);
    let arr2 = wf(&[with_cfg("x", json!([2]))], &[]);
    let base_arr = wf(&[with_cfg("x", json!([0]))], &[]);
    let m = run(&base_arr, &arr, &arr2, &user).unwrap();
    assert_eq!(m.conflicts[0].key, Key::Cfg("x".into(), "*".into()));
    assert_eq!(m.result.blocks[0].config, json!([1]));
}

#[test]
fn ad10_an_invalid_result_is_blocked_with_a_vietnamese_reason() {
    let base = wf(&[blk("x"), blk("y")], &[("x.out", "y.in")]);
    // A cycle: the live side wires y to x, the draft x to y already.
    let live = wf(
        &[blk("x"), blk("y")],
        &[("x.out", "y.in"), ("y.out", "x.in")],
    );
    let e = run(&base, &live, &base, &user);
    assert!(e.is_err());
    let e = e.unwrap_err();
    assert_eq!(e.by, BlockedBy::Invalid);
    assert!(
        e.reason.contains("vòng lặp") && e.reason.contains('x') && e.reason.contains('y'),
        "{e}"
    );
    // A wire to a port that does not exist.
    let draft = wf(
        &[blk("x"), blk("y")],
        &[("x.out", "y.in"), ("x.nope", "y.in")],
    );
    let e = run(&base, &base, &draft, &user).unwrap_err();
    assert_eq!(e.by, BlockedBy::Invalid);
    assert!(e.reason.contains("`y`") || e.reason.contains("`x`"), "{e}");
    assert!(e.reason.contains("nope"), "{e}");
    // A wire to a block another chat already removed leaves nothing dangling: it is refused.
    let gone = wf(&[blk("x")], &[]);
    let draft = wf(
        &[blk("x"), blk("y"), blk("z")],
        &[("x.out", "y.in"), ("z.out", "y.in")],
    );
    let e = run(&base, &gone, &draft, &chat).unwrap_err();
    assert_eq!(e.by, BlockedBy::Removed);
}

fn dir_with_job(block: &str, job: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    Queue::open(dir.path(), block)
        .unwrap()
        .push(job, b"{}")
        .unwrap();
    dir
}

#[test]
fn ad11_a_removal_that_a_job_needs_is_blocked_until_the_job_is_done() {
    let base = wf(&[blk("x"), blk("y")], &[]);
    let draft = wf(&[blk("x")], &[]);
    let dir = dir_with_job("y", "j1");
    let types = PortTypes::default();
    let e = merge(&base, &base, &draft, &user, &types, Some(dir.path())).unwrap_err();
    assert_eq!(e.by, BlockedBy::Jobs);
    assert!(e.reason.contains("`y`") && e.reason.contains('1'), "{e}");
    // The job finishes: the same draft merges.
    let q = Queue::open(dir.path(), "y").unwrap();
    q.remove("j1").unwrap();
    assert!(merge(&base, &base, &draft, &user, &types, Some(dir.path())).is_ok());
    // A block no job needs can go while a job waits elsewhere.
    let dir = dir_with_job("x", "j2");
    assert!(merge(&base, &base, &draft, &user, &types, Some(dir.path())).is_ok());
    let only_y = wf(&[blk("y")], &[]);
    assert!(merge(&base, &base, &only_y, &user, &types, Some(dir.path())).is_err());
}

#[test]
fn ad12_all_or_nothing_and_a_safe_edit_order() {
    // Five changes, the fourth blocked (c): the merge returns no edits at all.
    let base = wf(&[blk("x"), blk("y")], &[("x.out", "y.in")]);
    let mut draft = base.clone();
    draft.blocks[0].title = "1".into();
    draft.blocks[1].title = "2".into();
    draft.name = "3".into();
    draft
        .wires
        .push(serde_json::from_value(json!({"from": "y.out", "to": "x.in"})).unwrap());
    draft.description = "5".into();
    let e = run(&base, &base, &draft, &user).unwrap_err();
    assert_eq!(e.by, BlockedBy::Invalid);

    // The order: disconnect, remove, add, move, rename, config, connect, colour, info.
    let live = wf(&[blk("a"), blk("b"), blk("c")], &[("a.out", "b.in")]);
    let mut d = live.clone();
    d.wires.clear();
    d.blocks.remove(1);
    d.blocks
        .insert(1, serde_json::from_value(blk("n")).unwrap());
    d.blocks[0].position.x = 5.0;
    d.blocks[0].title = "T".into();
    d.blocks[0].config = json!({"k": 1});
    d.wires.push(
        serde_json::from_value(json!({"from": "a.out", "to": "n.in", "color": "red"})).unwrap(),
    );
    d.name = "Mới".into();
    let m = run(&live, &live, &d, &user).unwrap();
    let rank = |e: &Edit| match e {
        Edit::Disconnect { .. } => 0,
        Edit::RemoveBlock { .. } => 1,
        Edit::AddBlock { .. } => 2,
        Edit::MoveBlock { .. } => 3,
        Edit::RenameBlock { .. } => 4,
        Edit::SetBlockConfig { .. } => 5,
        Edit::Connect { .. } => 6,
        Edit::SetWireColor { .. } => 7,
        Edit::SetWorkflowInfo { .. } => 8,
    };
    let ranks: Vec<u8> = m.edits.iter().map(rank).collect();
    assert!(ranks.windows(2).all(|w| w[0] <= w[1]), "{ranks:?}");
    assert!(ranks.contains(&0) && ranks.contains(&1) && ranks.contains(&2) && ranks.contains(&8));
    // The block order: kept blocks in the live order, the new one after its predecessor.
    assert_eq!(ids(&m.result), ["a", "n", "c"]);
    // Applied one by one to a real editor, the edits end in the result with no step failing.
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("workflow.json"),
        serde_json::to_string(&live).unwrap(),
    )
    .unwrap();
    let ctx = Context::new();
    let _regs = register_builtins(&ctx).unwrap();
    let mut ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
    let before = ed.workflow().revision;
    ed.commit_merged(m.edits.clone(), "gộp").unwrap();
    assert_eq!(ed.workflow().revision, before + 1);
    let mut got = ed.workflow().clone();
    got.revision = m.result.revision;
    assert_eq!(got, m.result);
}
