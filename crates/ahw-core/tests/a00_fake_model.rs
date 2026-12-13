//! A-00: the fake model server plays its script in the `openai` and
//! `anthropic` formats (fixed reply, tool request, 429 with `Retry-After`,
//! 500, slow), and `ahw-test-plugin tool ...` speaks the tool protocol.
//! Everything is local; no real provider is called.

#[path = "support/fake_model.rs"]
mod fake_model;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use fake_model::FakeModel;
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn agent(timeout: Option<Duration>) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(timeout)
        .build()
        .new_agent()
}

/// POST `body` to `url`; returns (status, retry-after header, json body).
fn post(url: &str, body: Value) -> (u16, Option<String>, Value) {
    let mut resp = agent(None)
        .post(url)
        .header("content-type", "application/json")
        .send(body.to_string())
        .expect("fake model answers");
    let retry = resp
        .headers()
        .get("retry-after")
        .map(|v| v.to_str().expect("ascii header").to_owned());
    let text = resp.body_mut().read_to_string().expect("body");
    (
        resp.status().as_u16(),
        retry,
        serde_json::from_str(&text).expect("json body"),
    )
}

fn openai(fake: &FakeModel) -> String {
    format!("{}/v1/chat/completions", fake.url)
}

fn anthropic(fake: &FakeModel) -> String {
    format!("{}/v1/messages", fake.url)
}

#[test]
fn a00_01_openai_fixed_reply() {
    let fake = FakeModel::from_value(
        json!({ "steps": [{ "text": "xin chào", "tokens_in": 12, "tokens_out": 3 }] }),
    );
    let (status, _, body) = post(
        &openai(&fake),
        json!({ "model": "m1", "messages": [{ "role": "user", "content": "hi" }] }),
    );
    assert_eq!(status, 200);
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "m1");
    assert_eq!(body["choices"][0]["message"]["content"], "xin chào");
    assert_eq!(body["choices"][0]["finish_reason"], "stop");
    assert_eq!(body["usage"]["prompt_tokens"], 12);
    assert_eq!(body["usage"]["completion_tokens"], 3);
    let reqs = fake.requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].path, "/v1/chat/completions");
    assert_eq!(reqs[0].body["messages"][0]["content"], "hi");
}

#[test]
fn a00_02_anthropic_fixed_reply() {
    let fake = FakeModel::from_value(
        json!({ "steps": [{ "text": "xin chào", "tokens_in": 7, "tokens_out": 2 }] }),
    );
    let (status, _, body) = post(&anthropic(&fake), json!({ "model": "c1", "messages": [] }));
    assert_eq!(status, 200);
    assert_eq!(body["type"], "message");
    assert_eq!(body["model"], "c1");
    assert_eq!(
        body["content"],
        json!([{ "type": "text", "text": "xin chào" }])
    );
    assert_eq!(body["stop_reason"], "end_turn");
    assert_eq!(
        body["usage"],
        json!({ "input_tokens": 7, "output_tokens": 2 })
    );
}

#[test]
fn a00_03_tool_request_then_reply_both_formats() {
    let script = json!({ "steps": [
        { "tool": { "name": "read", "input": { "path": "a.txt" } }, "tokens_in": 5, "tokens_out": 1 },
        { "text": "xong", "tokens_in": 9, "tokens_out": 2 }
    ] });

    let fake = FakeModel::from_value(script.clone());
    let (_, _, first) = post(&openai(&fake), json!({ "model": "m" }));
    let call = &first["choices"][0];
    assert_eq!(call["finish_reason"], "tool_calls");
    assert_eq!(call["message"]["content"], Value::Null);
    let tc = &call["message"]["tool_calls"][0];
    assert_eq!(tc["type"], "function");
    assert_eq!(tc["function"]["name"], "read");
    let args: Value = serde_json::from_str(tc["function"]["arguments"].as_str().expect("string"))
        .expect("arguments are a json string");
    assert_eq!(args, json!({ "path": "a.txt" }));
    let (_, _, second) = post(
        &openai(&fake),
        json!({ "model": "m", "messages": [{ "role": "tool", "content": "file text" }] }),
    );
    assert_eq!(second["choices"][0]["message"]["content"], "xong");
    assert_eq!(
        fake.requests()[1].body["messages"][0]["content"],
        "file text"
    );

    let fake = FakeModel::from_value(script);
    let (_, _, first) = post(&anthropic(&fake), json!({ "model": "c" }));
    assert_eq!(first["stop_reason"], "tool_use");
    let block = &first["content"][0];
    assert_eq!(block["type"], "tool_use");
    assert_eq!(block["name"], "read");
    assert_eq!(block["input"], json!({ "path": "a.txt" }));
    assert!(block["id"].as_str().is_some_and(|s| !s.is_empty()));
    let (_, _, second) = post(&anthropic(&fake), json!({ "model": "c" }));
    assert_eq!(second["content"][0]["text"], "xong");
    assert_eq!(fake.requests().len(), 2);
}

#[test]
fn a00_04_rate_limit_with_retry_after() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 429, "retry_after": 2 }] }));
    let (status, retry, body) = post(&openai(&fake), json!({}));
    assert_eq!(status, 429);
    assert_eq!(retry.as_deref(), Some("2"));
    assert!(body["error"]["message"].is_string());

    let (status, retry, body) = post(&anthropic(&fake), json!({}));
    assert_eq!(status, 429);
    assert_eq!(retry.as_deref(), Some("2"));
    assert_eq!(body["type"], "error");
    assert_eq!(body["error"]["type"], "rate_limit_error");
}

#[test]
fn a00_05_server_error() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 500 }] }));
    let (status, retry, body) = post(&openai(&fake), json!({}));
    assert_eq!((status, retry), (500, None));
    assert!(body["error"].is_object());
    let (status, _, body) = post(&anthropic(&fake), json!({}));
    assert_eq!(status, 500);
    assert_eq!(body["error"]["type"], "api_error");
}

#[test]
fn a00_06_slow_reply_times_out_the_client() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "delay_ms": 1500, "text": "muộn" }] }));
    let started = Instant::now();
    let err = agent(Some(Duration::from_millis(300)))
        .post(&openai(&fake))
        .send("{}")
        .expect_err("client gives up first");
    assert!(matches!(err, ureq::Error::Timeout(_)), "{err:?}");
    assert!(started.elapsed() < Duration::from_millis(1400));

    // Waiting long enough gets the reply.
    let started = Instant::now();
    let (status, _, body) = post(&openai(&fake), json!({}));
    assert_eq!(status, 200);
    assert_eq!(body["choices"][0]["message"]["content"], "muộn");
    assert!(started.elapsed() >= Duration::from_millis(1500));
}

#[test]
fn a00_07_script_from_file_last_step_repeats_unknown_path_404() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("script.json");
    std::fs::write(
        &path,
        r#"{ "steps": [ { "text": "một" }, { "tool": { "name": "read", "input": {} } } ] }"#,
    )
    .expect("write script");
    let fake = FakeModel::from_file(&path);
    let reply = |fake: &FakeModel| post(&anthropic(fake), json!({})).2["stop_reason"].clone();
    assert_eq!(reply(&fake), "end_turn");
    assert_eq!(reply(&fake), "tool_use");
    assert_eq!(reply(&fake), "tool_use");
    assert_eq!(post(&format!("{}/nope", fake.url), json!({})).0, 404);
}

#[test]
fn a00_08_requests_keep_headers() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    agent(None)
        .post(&anthropic(&fake))
        .header("x-api-key", "test-only")
        .header("anthropic-version", "2023-06-01")
        .send("{}")
        .expect("answer");
    let req = &fake.requests()[0];
    assert_eq!(req.header("x-api-key"), Some("test-only"));
    assert_eq!(req.header("anthropic-version"), Some("2023-06-01"));
}

/// Runs `ahw-test-plugin tool <mode>` in `dir` with `args` on stdin.
fn run_tool(mode: &str, args: Value, dir: &std::path::Path) -> (bool, Value) {
    let mut child = Command::new(PLUGIN)
        .args(["tool", mode])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start plugin");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(args.to_string().as_bytes())
        .expect("write stdin");
    let out = child.wait_with_output().expect("plugin exits");
    let stdout: Value = serde_json::from_slice(&out.stdout).expect("json on stdout");
    (out.status.success(), stdout)
}

#[test]
fn a00_09_test_plugin_tool_modes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let (ok, out) = run_tool("echo", json!({ "path": "a.txt" }), dir.path());
    assert!(ok);
    assert_eq!(out, json!({ "result": { "path": "a.txt" } }));

    let (ok, out) = run_tool("fail", json!({}), dir.path());
    assert!(!ok);
    assert!(out["error"].is_string());

    let (ok, out) = run_tool(
        "write-file",
        json!({ "path": "out.txt", "content": "nội dung" }),
        dir.path(),
    );
    assert!(ok);
    assert_eq!(out["result"]["written"], "out.txt");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("out.txt")).expect("written"),
        "nội dung"
    );
}
