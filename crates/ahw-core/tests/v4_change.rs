use ahw_core::change::{Change, ChangeError, Edit};
use ahw_core::model::{Block, Position, Wire, Workflow};
use serde_json::json;

fn wf() -> Workflow {
    Workflow::from_json(
        &json!({
            "schema_version": 1,
            "name": "Luồng",
            "description": "Mô tả",
            "revision": 3,
            "blocks": [
                { "id": "a", "kind": "manual_input", "title": "A",
                  "position": { "x": 0.0, "y": 0.0 },
                  "outputs": [{ "name": "out", "type": "text" }] },
                { "id": "b", "kind": "process", "position": { "x": 100.0, "y": 0.0 },
                  "inputs": [{ "name": "in", "type": "text" }],
                  "outputs": [{ "name": "out", "type": "text" }],
                  "config": { "cmd": "x" } },
                { "id": "c", "kind": "write_files", "position": { "x": 200.0, "y": 0.0 },
                  "inputs": [{ "name": "in", "type": "text" }] },
                { "id": "d", "kind": "write_files", "position": { "x": 200.0, "y": 100.0 },
                  "inputs": [{ "name": "in", "type": "text" }] }
            ],
            "wires": [
                { "from": "a.out", "to": "b.in", "color": "red" },
                { "from": "a.out", "to": "d.in" },
                { "from": "b.out", "to": "c.in" }
            ]
        })
        .to_string(),
    )
    .unwrap()
}

fn new_block() -> Block {
    Block {
        id: "e".into(),
        kind: "write_files".into(),
        title: String::new(),
        description: String::new(),
        position: Position { x: 5.0, y: 6.0 },
        inputs: vec![],
        outputs: vec![],
        config: json!({}),
    }
}

fn edits() -> Vec<Edit> {
    vec![
        Edit::AddBlock {
            index: 4,
            block: new_block(),
            wires: vec![],
        },
        Edit::RemoveBlock { id: "b".into() },
        Edit::MoveBlock {
            id: "b".into(),
            position: Position { x: 1.0, y: 2.0 },
        },
        Edit::RenameBlock {
            id: "b".into(),
            title: "Xử lý".into(),
        },
        Edit::Connect {
            index: 3,
            wire: Wire {
                from: "b.out".into(),
                to: "d.in".into(),
                color: String::new(),
            },
        },
        Edit::Disconnect {
            from: "a.out".into(),
            to: "b.in".into(),
        },
        Edit::SetWireColor {
            from: "a.out".into(),
            to: "b.in".into(),
            color: "blue".into(),
        },
        Edit::SetBlockConfig {
            id: "b".into(),
            config: json!({ "cmd": "y" }),
        },
        Edit::SetWorkflowInfo {
            name: "Tên mới".into(),
            description: "Mô tả mới".into(),
        },
    ]
}

#[test]
fn v4_01_inverse_restores_every_field() {
    for e in edits() {
        let before = wf();
        let mut w = before.clone();
        let change = Change::apply(&mut w, e.clone()).unwrap();
        assert_ne!(w, before, "{e:?} changed nothing");
        change.inverse.apply(&mut w).unwrap();
        assert_eq!(w, before, "{e:?}");
        assert_eq!(
            serde_json::to_value(&w).unwrap(),
            serde_json::to_value(&before).unwrap()
        );
    }
}

#[test]
fn v4_02_forward_after_inverse_redoes() {
    for e in edits() {
        let mut w = wf();
        let change = Change::apply(&mut w, e.clone()).unwrap();
        let after = w.clone();
        change.inverse.apply(&mut w).unwrap();
        change.forward.apply(&mut w).unwrap();
        assert_eq!(w, after, "{e:?}");
    }
}

#[test]
fn v4_03_remove_block_takes_its_wires_and_inverse_restores_order() {
    let before = wf();
    let mut w = before.clone();
    let change = Change::apply(&mut w, Edit::RemoveBlock { id: "b".into() }).unwrap();
    assert!(w.blocks.iter().all(|b| b.id != "b"));
    assert_eq!(w.wires.len(), 1);
    assert_eq!(w.wires[0].name(), "a.out -> d.in");
    change.inverse.apply(&mut w).unwrap();
    assert_eq!(w.blocks, before.blocks);
    assert_eq!(w.wires, before.wires);
}

#[test]
fn v4_04_unknown_block_is_an_error_naming_it() {
    let missing = vec![
        Edit::RemoveBlock { id: "zz".into() },
        Edit::MoveBlock {
            id: "zz".into(),
            position: Position::default(),
        },
        Edit::RenameBlock {
            id: "zz".into(),
            title: "t".into(),
        },
        Edit::SetBlockConfig {
            id: "zz".into(),
            config: json!({}),
        },
        Edit::Connect {
            index: 0,
            wire: Wire {
                from: "a.out".into(),
                to: "zz.in".into(),
                color: String::new(),
            },
        },
    ];
    for e in missing {
        let before = wf();
        let mut w = before.clone();
        let err = Change::apply(&mut w, e.clone()).unwrap_err();
        assert_eq!(err, ChangeError::UnknownBlock("zz".into()), "{e:?}");
        assert!(err.to_string().contains("zz"));
        assert_eq!(w, before, "{e:?}");
    }
}

#[test]
fn v4_05_edits_leave_unrelated_blocks_and_wires_alone() {
    for e in edits() {
        let before = wf();
        let mut w = before.clone();
        Change::apply(&mut w, e.clone()).unwrap();
        for b in before.blocks.iter().filter(|b| b.id != "b") {
            assert_eq!(w.blocks.iter().find(|x| x.id == b.id), Some(b), "{e:?}");
        }
        // Only wires touching `b` or the a->b wire itself may change.
        for wire in before.wires.iter().filter(|x| !x.name().contains("b.")) {
            assert!(w.wires.contains(wire), "{e:?} lost {}", wire.name());
        }
        if !matches!(e, Edit::SetWorkflowInfo { .. }) {
            assert_eq!(
                (&w.name, &w.description),
                (&before.name, &before.description)
            );
        }
        assert_eq!(w.revision, before.revision, "{e:?}");
    }
}
