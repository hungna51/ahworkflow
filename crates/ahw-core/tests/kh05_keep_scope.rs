//! KH-05 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): a kept conversation belongs to one
//! (workflow, module, key) and lives inside the workflow folder.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::collections::BTreeSet;
use std::path::Path;

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, texts};
use serde_json::json;

/// FNV-1a of the key as 16 hex digits, the way `engine/sourcing.rs` names its files.
fn fnv(key: &str) -> String {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}.json")
}

fn files(dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.insert(p.strip_prefix(dir).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    out
}

fn rig() -> Kr {
    Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": [{ "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[
            ("ai1", json!({ "prompt": "một: {{in.ma}}", "tools": null })),
            ("ai2", json!({ "prompt": "hai: {{in.ma}}", "tools": null })),
        ],
    )
}

#[test]
fn kh05_each_module_keeps_its_own_conversation() {
    let kr = rig();
    let before = files(&kr.data());
    kr.go("D-1");
    let name = fnv("D-1");
    for block in ["ai1", "ai2"] {
        let path = kr.wf().join("state/conversations").join(block).join(&name);
        assert!(path.is_file(), "{}", path.display());
        assert_eq!(path, kr.conv_path(block, "D-1"));
    }
    assert_eq!(files(&kr.data()), before, "nothing outside the workflow");

    let first = kr.fake.requests().len();
    kr.go("D-1");
    let later = &kr.bodies()[first..];
    assert_eq!(later.len(), 2);
    for body in later {
        let msgs = texts(body);
        let own = if msgs.last().unwrap().1.starts_with("một") {
            "một"
        } else {
            "hai"
        };
        let other = if own == "một" { "hai" } else { "một" };
        assert_eq!(msgs.len(), 3, "{msgs:?}");
        assert!(msgs.iter().all(|(_, t)| !t.starts_with(other)), "{msgs:?}");
    }
}

#[test]
fn kh05_two_workflows_do_not_share_a_conversation() {
    let (one, two) = (rig(), rig());
    one.go("D-1");
    let job = two.go("D-1");
    let events = two.of_kind(&job, "ai_keep");
    let reasons: Vec<_> = events
        .iter()
        .map(|e| (e["action"].clone(), e["reason"].clone()))
        .collect();
    assert_eq!(reasons, vec![(json!("fresh"), json!("none")); 2]);
    assert_ne!(one.wf(), two.wf());
}
