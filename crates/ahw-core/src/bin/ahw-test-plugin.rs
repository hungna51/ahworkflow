//! Fake process plugin for tests (plan.md §9). Speaks the plugin protocol:
//! reads `{ "job", "inputs" }` on stdin, writes `{ "outputs" }` on stdout.
//! The first argument picks the behaviour:
//!   echo      (default) outputs = inputs
//!   request   outputs = { "request": <the whole stdin json> }
//!   fail <n>  exit 1 on the first n runs in this working directory, then echo
//!   wait75 <key> [n]  on the first n runs in this working directory (default: every run)
//!             print `{ "wait": <key>, "reason": "cho <key>" }` and exit 75, then echo
//!   hang      never return (for timeout tests)
//!   hang_once never return the first run in this working directory, then echo
//!   sleep <s> wait <s> seconds, then echo
//!   garbage   print text that is not json
//!   exit <n>  print a note on stderr and exit with code <n>
//!   noise <n> write <n> bytes on stderr, then echo
//!   idle      sleep forever without reading stdin (a helper process)
//!   tree      start an `idle` child (pid in `child.pid`) that shares our pipes, then hang
//!   write     write the `file` input into a file named by the `name` input, outputs = { "result": "wrote" }
//!   tool <m>  a G4 tool: echo | fail | write-file (see `tool`)
//!   settings [fail]  outputs = { "settings", "reversed" }: the `AHW_SETTING_*` variables and
//!             each value reversed; `fail` prints them on stderr and exits 1
//!   argv ...  outputs = { "argv": <the arguments after `argv`>, "env": <$AHW_T or null> }
//!   tab <json>      print <json> as it is (a plugin tab's reply)
//!   tab-file <f>    print the file <f> of the working directory (a view too long for a command line)
//!   tab-argv ...    a text view that shows the arguments after `tab-argv`
//!   tab-echo        a text view whose text is the JSON `{ stdin, settings, argv }` it got (G8)
//!   tab-rows <n>    a table view with n rows
//!   tab-text <n>    a text view of n letters
//!   cli <m>   a G4 `cli` model: stdin is plain text (see `cli`)
//!   listen <script>  a G7 listener driven by a script of JSON lines (see `listen`)

use std::io::Read;
use std::process::ExitCode;

const ATTEMPTS_FILE: &str = ".ahw-test-plugin-attempts";
const HUNG_FILE: &str = ".ahw-test-plugin-hung";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("idle") {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
    if args.first().map(String::as_str) == Some("listen") {
        return listen(args.get(1).map(String::as_str));
    }
    let mut stdin = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut stdin) {
        eprintln!("ahw-test-plugin: cannot read stdin: {e}");
        return ExitCode::FAILURE;
    }
    if args.first().map(String::as_str) == Some("cli") {
        if let Some(mode @ ("session" | "session-gone" | "no-session")) =
            args.get(1).map(String::as_str)
        {
            return cli_session(mode, &args, &stdin);
        }
        return cli(args.get(1).map(String::as_str), &stdin);
    }
    let request: serde_json::Value = match serde_json::from_str(&stdin) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("ahw-test-plugin: stdin is not json: {e}");
            return ExitCode::FAILURE;
        }
    };

    let hung_before = std::path::Path::new(HUNG_FILE).exists();
    match args.first().map(String::as_str).unwrap_or("echo") {
        "echo" => {}
        "request" => {
            println!(
                "{}",
                serde_json::json!({ "outputs": { "request": request } })
            );
            return ExitCode::SUCCESS;
        }
        "fail" => {
            let fails: u32 = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
            let attempts: u32 = std::fs::read_to_string(ATTEMPTS_FILE)
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(0)
                + 1;
            if let Err(e) = std::fs::write(ATTEMPTS_FILE, attempts.to_string()) {
                eprintln!("ahw-test-plugin: cannot count attempts: {e}");
                return ExitCode::FAILURE;
            }
            if attempts <= fails {
                eprintln!("ahw-test-plugin: planned failure {attempts}/{fails}");
                return ExitCode::FAILURE;
            }
        }
        "wait75" => {
            let key = args.get(1).map_or("k", String::as_str);
            let waits: u32 = args.get(2).and_then(|n| n.parse().ok()).unwrap_or(u32::MAX);
            let runs = std::fs::read_to_string(ATTEMPTS_FILE).ok();
            let runs: u32 = runs.and_then(|s| s.trim().parse().ok()).unwrap_or(0) + 1;
            let _ = std::fs::write(ATTEMPTS_FILE, runs.to_string());
            if runs <= waits {
                println!(
                    "{}",
                    serde_json::json!({ "wait": key, "reason": format!("cho {key}") })
                );
                return ExitCode::from(75);
            }
        }
        "hang" => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
        "hang_once" => {
            if !hung_before {
                let _ = std::fs::write(HUNG_FILE, "");
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            }
        }
        "sleep" => {
            let secs: f64 = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(1.0);
            std::thread::sleep(std::time::Duration::from_secs_f64(secs));
        }
        "tree" => {
            let mut child = std::process::Command::new(std::env::current_exe().expect("own path"))
                .arg("idle")
                .spawn()
                .expect("start child");
            let _ = std::fs::write("child.pid", child.id().to_string());
            // Blocks for good, like the real tool a cancel or timeout must stop.
            let _ = child.wait();
            return ExitCode::SUCCESS;
        }
        "exit" => {
            let code: u8 = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
            eprintln!("ahw-test-plugin: exiting with {code}");
            return ExitCode::from(code);
        }
        "noise" => {
            let n: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            let _ = std::io::Write::write_all(&mut std::io::stderr(), &vec![b'x'; n]);
        }
        "tab" => {
            println!("{}", args.get(1).map_or("", String::as_str));
            return ExitCode::SUCCESS;
        }
        "tab-echo" => {
            let settings: serde_json::Map<_, _> = settings().map(|(k, v)| (k, v.into())).collect();
            let seen = serde_json::json!({ "stdin": request, "settings": settings, "argv": args });
            println!(
                "{}",
                serde_json::json!({ "view": "text", "text": seen.to_string() })
            );
            return ExitCode::SUCCESS;
        }
        "tab-file" => {
            let name = args.get(1).map_or("", String::as_str);
            println!("{}", std::fs::read_to_string(name).unwrap_or_default());
            return ExitCode::SUCCESS;
        }
        "tab-argv" => {
            println!(
                "{}",
                serde_json::json!({ "view": "text", "text": args[1..].join(" ") })
            );
            return ExitCode::SUCCESS;
        }
        "tab-rows" => {
            let n: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            let rows: Vec<_> = (0..n).map(|i| vec![i.to_string()]).collect();
            println!(
                "{}",
                serde_json::json!({ "view": "table", "columns": ["n"], "rows": rows })
            );
            return ExitCode::SUCCESS;
        }
        "tab-text" => {
            let n: usize = args.get(1).and_then(|n| n.parse().ok()).unwrap_or(0);
            println!(
                "{}",
                serde_json::json!({ "view": "text", "text": "a".repeat(n) })
            );
            return ExitCode::SUCCESS;
        }
        "settings" => {
            if args.get(1).map(String::as_str) == Some("fail") {
                for (k, v) in settings() {
                    eprintln!("{k}={v}");
                }
                return ExitCode::FAILURE;
            }
            let reversed: serde_json::Map<_, _> = settings()
                .map(|(k, v)| (k, v.chars().rev().collect::<String>().into()))
                .collect();
            let settings: serde_json::Map<_, _> = settings().map(|(k, v)| (k, v.into())).collect();
            println!(
                "{}",
                serde_json::json!({ "outputs": { "settings": settings, "reversed": reversed } })
            );
            return ExitCode::SUCCESS;
        }
        "argv" => {
            let env = std::env::var("AHW_T").ok();
            println!(
                "{}",
                serde_json::json!({ "outputs": { "argv": &args[1..], "env": env } })
            );
            return ExitCode::SUCCESS;
        }
        "write" => {
            let input = |k: &str| request["inputs"][k].as_str().unwrap_or_default().to_owned();
            if let Err(e) = std::fs::write(input("name"), input("file")) {
                eprintln!("ahw-test-plugin: cannot write: {e}");
                return ExitCode::FAILURE;
            }
            println!(
                "{}",
                serde_json::json!({ "outputs": { "result": "wrote" } })
            );
            return ExitCode::SUCCESS;
        }
        // Tool protocol (G4 plan.md §7): stdin = the arguments the model sent,
        // stdout = `{ "result": .. }` or `{ "error": .. }`.
        "tool" => return tool(args.get(1).map(String::as_str), &request),
        "garbage" => {
            println!("this is not json");
            return ExitCode::SUCCESS;
        }
        other => {
            eprintln!("ahw-test-plugin: unknown mode `{other}`");
            return ExitCode::FAILURE;
        }
    }

    let outputs = request
        .get("inputs")
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    println!("{}", serde_json::json!({ "outputs": outputs }));
    ExitCode::SUCCESS
}

/// A fake CLI agent; the reply echoes the prompt. `usage`: JSON shaped like
/// `claude -p --output-format json` (`result`, `usage`). `plain`: the prompt as
/// plain text. `fail`: stderr note, exit 1. `hang`: never return. `tree`: start
/// an `idle` child (pid in `child.pid`), then block on it.
fn cli(mode: Option<&str>, prompt: &str) -> ExitCode {
    match mode.unwrap_or("plain") {
        "usage" => println!(
            "{}",
            serde_json::json!({ "type": "result", "result": prompt,
                "usage": { "input_tokens": 11, "output_tokens": 7 } })
        ),
        "plain" => print!("{prompt}"),
        "fail" => {
            eprintln!("ahw-test-plugin: planned cli failure");
            return ExitCode::FAILURE;
        }
        "hang" => loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        },
        "tree" => {
            let mut child = std::process::Command::new(std::env::current_exe().expect("own path"))
                .arg("idle")
                .spawn()
                .expect("start child");
            let _ = std::fs::write("child.pid", child.id().to_string());
            let _ = child.wait();
        }
        other => {
            eprintln!("ahw-test-plugin: unknown cli mode `{other}`");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// A fake CLI that keeps sessions (G12 tests): `cli <mode> <dir> [flags]`. `dir` holds the
/// fake store: `sessions/s-<n>` is made for each answer, `calls.jsonl` gets a line per run with
/// the arguments, the stdin and the time in and out, and `replies.jsonl` (optional) one json
/// per run to say `usage`, `total_cost_usd`, `delay_ms` and `fail`. Modes: `session` answers
/// with a `session_id`; `session-gone` fails when asked to `--resume`; `no-session` never
/// says a `session_id`.
fn cli_session(mode: &str, args: &[String], prompt: &str) -> ExitCode {
    use std::io::Write;
    let now = || {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        since.map_or(0, |d| d.as_millis() as u64)
    };
    let dir = std::path::PathBuf::from(args.get(2).map_or(".", String::as_str));
    let start = now();
    let calls = dir.join("calls.jsonl");
    let done = std::fs::read_to_string(&calls).map_or(0, |t| t.lines().count());
    let reply = std::fs::read_to_string(dir.join("replies.jsonl"))
        .ok()
        .and_then(|t| t.lines().nth(done).map(str::to_owned))
        .and_then(|l| serde_json::from_str::<serde_json::Value>(&l).ok())
        .unwrap_or_default();
    let resume = args
        .iter()
        .position(|a| a == "--resume")
        .and_then(|i| args.get(i + 1));
    if let Some(ms) = reply["delay_ms"].as_u64() {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
    let record = |gone: bool| {
        let line = serde_json::json!({ "args": args, "stdin": prompt, "resume": resume,
            "start_ms": start, "end_ms": now(), "gone": gone });
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&calls)
        {
            let _ = writeln!(f, "{line}");
        }
    };
    if mode == "session-gone" && resume.is_some() {
        record(true);
        eprintln!("ahw-test-plugin: no such session");
        return ExitCode::FAILURE;
    }
    let sessions = dir.join("sessions");
    let made = std::fs::read_dir(&sessions).map_or(0, |d| d.count());
    let id = format!("s-{}", made + 1);
    let _ = std::fs::create_dir_all(sessions.join(&id));
    let usage = if reply["usage"].is_null() {
        serde_json::json!({ "input_tokens": 11, "output_tokens": 7 })
    } else {
        reply["usage"].clone()
    };
    let mut out = serde_json::json!({ "type": "result", "result": format!("ok-{}", done + 1), "usage": usage });
    if mode != "no-session" {
        out["session_id"] = serde_json::json!(id);
    }
    if !reply["total_cost_usd"].is_null() {
        out["total_cost_usd"] = reply["total_cost_usd"].clone();
    }
    println!("{out}");
    record(false);
    if reply["fail"] == true {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// The `AHW_SETTING_*` variables this process got (G5b P4).
fn settings() -> impl Iterator<Item = (String, String)> {
    std::env::vars().filter(|(k, _)| k.starts_with("AHW_SETTING_"))
}

/// `tool echo`: result = the arguments. `tool fail`: an error object and exit 1.
/// `tool write-file`: write `content` to `path` (relative to the working dir).
fn tool(mode: Option<&str>, args: &serde_json::Value) -> ExitCode {
    match mode.unwrap_or("echo") {
        "echo" => println!("{}", serde_json::json!({ "result": args })),
        // `tool read-file`: the text of the file at `path` (G12 test of masked secrets).
        "read-file" => {
            let path = args["inputs"]["path"].as_str().unwrap_or_default();
            let text = std::fs::read_to_string(path).unwrap_or_default();
            println!("{}", serde_json::json!({ "result": text }));
        }
        // `tool big`: a result of `bytes` characters (G12 tests of a long conversation).
        "big" => {
            let bytes = args["inputs"]["bytes"].as_u64().unwrap_or(0);
            let result = "x".repeat(bytes as usize);
            println!("{}", serde_json::json!({ "result": result }));
        }
        "fail" => {
            println!("{}", serde_json::json!({ "error": "planned tool failure" }));
            eprintln!("ahw-test-plugin: planned tool failure");
            return ExitCode::FAILURE;
        }
        "write-file" => {
            let path = args.get("path").and_then(|v| v.as_str());
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            let Some(path) = path else {
                println!("{}", serde_json::json!({ "error": "missing `path`" }));
                return ExitCode::FAILURE;
            };
            if let Err(e) = std::fs::write(path, content) {
                println!("{}", serde_json::json!({ "error": e.to_string() }));
                return ExitCode::FAILURE;
            }
            println!("{}", serde_json::json!({ "result": { "written": path } }));
        }
        other => {
            eprintln!("ahw-test-plugin: unknown tool mode `{other}`");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

fn append_line(path: &std::path::Path, line: &str) {
    use std::io::Write;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path);
    if let Ok(mut f) = file {
        let _ = f.write_all(format!("{line}\n").as_bytes());
    }
}

/// A G7 listener for tests (G7 plan section 3). `script` holds one JSON step per line:
///   {"send": <line>}     print that JSON line
///   {"raw": "<text>"}    print the text as it is (a broken line)
///   {"expect": "<type>"} wait for a line of that type from the engine
///   {"sleep_ms": n}      sleep
///   {"exit": code}       leave with that code
///   {"stderr": "<text>"} | {"stderr_env": "<variable>"} | {"stderr_bytes": n}
///                        print the text, the variable's value, or n bytes on stderr
///   {"spawn_idle": true} start an `idle` child that shares our pipes (pid in `child.pid`)
/// Every start adds `{ "pid", "cwd", "settings" }` to `starts.jsonl` beside the script, and
/// every line received goes to `received.jsonl` there. After the last step it waits for
/// stdin to close and leaves with 0.
fn listen(script: Option<&str>) -> ExitCode {
    use std::io::{BufRead, Write};
    let Some(script) = script.map(std::path::Path::new) else {
        eprintln!("ahw-test-plugin: listen needs a script file");
        return ExitCode::from(2);
    };
    let steps = match std::fs::read_to_string(script) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ahw-test-plugin: {}: {e}", script.display());
            return ExitCode::from(2);
        }
    };
    let dir = match script.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_owned(),
        _ => std::path::PathBuf::from("."),
    };
    let settings: serde_json::Map<String, serde_json::Value> = std::env::vars()
        .filter(|(k, _)| k.starts_with("AHW_SETTING_"))
        .map(|(k, v)| (k, v.into()))
        .collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let start = serde_json::json!({ "pid": std::process::id(), "cwd": cwd, "settings": settings });
    append_line(&dir.join("starts.jsonl"), &start.to_string());

    let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
    let received = dir.join("received.jsonl");
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            append_line(&received, &line);
            let parsed = serde_json::from_str(&line).unwrap_or(serde_json::Value::Null);
            if tx.send(parsed).is_err() {
                break;
            }
        }
    });
    let print = |text: &str| {
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{text}").and_then(|()| out.flush());
    };
    for step in steps.lines().filter(|l| !l.trim().is_empty()) {
        let step: serde_json::Value = match serde_json::from_str(step) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("ahw-test-plugin: bad step {step}: {e}");
                return ExitCode::from(2);
            }
        };
        if let Some(line) = step.get("send") {
            print(&line.to_string());
        } else if let Some(text) = step["raw"].as_str() {
            print(text);
        } else if let Some(kind) = step["expect"].as_str() {
            loop {
                match rx.recv() {
                    Ok(line) if line.get(kind).is_some() => break,
                    Ok(_) => {}
                    // stdin closed: the engine is stopping.
                    Err(_) => return ExitCode::SUCCESS,
                }
            }
        } else if let Some(ms) = step["sleep_ms"].as_u64() {
            std::thread::sleep(std::time::Duration::from_millis(ms));
        } else if let Some(code) = step["exit"].as_u64() {
            return ExitCode::from(code as u8);
        } else if let Some(text) = step["stderr"].as_str() {
            eprintln!("{text}");
        } else if let Some(name) = step["stderr_env"].as_str() {
            eprintln!("{}", std::env::var(name).unwrap_or_default());
        } else if step["spawn_idle"] == true {
            let exe = std::env::current_exe().expect("own path");
            let child = std::process::Command::new(exe).arg("idle").spawn();
            // Left running on purpose: the test checks that the engine ends it.
            #[allow(clippy::zombie_processes)]
            let child = child.expect("start child");
            let _ = std::fs::write(dir.join("child.pid"), child.id().to_string());
        } else if let Some(n) = step["stderr_bytes"].as_u64() {
            let line = "x".repeat(99);
            for _ in 0..n.div_ceil(100) {
                eprintln!("{line}");
            }
        } else {
            eprintln!("ahw-test-plugin: unknown step {step}");
            return ExitCode::from(2);
        }
    }
    while rx.recv().is_ok() {}
    ExitCode::SUCCESS
}
