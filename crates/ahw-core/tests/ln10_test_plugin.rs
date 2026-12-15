//! G7 L1, LN-10: the scripted listener of `ahw-test-plugin` (spec item 34).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn start(dir: &std::path::Path, steps: &[Value]) -> std::process::Child {
    let text: String = steps.iter().map(|s| format!("{s}\n")).collect();
    fs::write(dir.join("s.jsonl"), text).unwrap();
    Command::new(PLUGIN)
        .args(["listen", "s.jsonl"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn ln_10_the_script_steps_do_what_they_say() {
    let tmp = tempfile::tempdir().unwrap();
    let steps = [
        json!({ "send": { "job": { "block": "n1", "key": "k" } } }),
        json!({ "raw": "khong phai json" }),
        json!({ "expect": "ack" }),
        json!({ "sleep_ms": 10 }),
        json!({ "send": { "x": 1 } }),
        json!({ "exit": 7 }),
    ];
    let mut child = start(tmp.path(), &steps);
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = || out.next().unwrap().unwrap();

    let sent: Value = serde_json::from_str(&next()).unwrap();
    assert_eq!(sent, json!({ "job": { "block": "n1", "key": "k" } }));
    assert_eq!(next(), "khong phai json", "raw is printed as it is");

    // `expect` waits for a line of that type, past lines of other types.
    writeln!(stdin, "{}", json!({ "blocks": [] })).unwrap();
    writeln!(stdin, "{}", json!({ "ack": "k" })).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&next()).unwrap(),
        json!({ "x": 1 })
    );
    assert_eq!(child.wait().unwrap().code(), Some(7));

    let got = fs::read_to_string(tmp.path().join("received.jsonl")).unwrap();
    let got: Vec<Value> = got
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        got,
        [json!({ "blocks": [] }), json!({ "ack": "k" })],
        "in order"
    );
}

#[test]
fn ln_10_after_the_script_it_waits_for_stdin_to_close_and_exits_0() {
    let tmp = tempfile::tempdir().unwrap();
    let mut child = start(tmp.path(), &[]);
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin, "{}", json!({ "ready": true })).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        child.try_wait().unwrap().is_none(),
        "still there while stdin is open"
    );
    drop(stdin);
    assert_eq!(child.wait().unwrap().code(), Some(0));
    let got = fs::read_to_string(tmp.path().join("received.jsonl")).unwrap();
    assert_eq!(got.trim(), json!({ "ready": true }).to_string());
}
