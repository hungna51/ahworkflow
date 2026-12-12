//! Fake process plugin for tests (plan.md §9). Speaks the plugin protocol:
//! reads `{ "job", "inputs" }` on stdin, writes `{ "outputs" }` on stdout.
//! The first argument picks the behaviour:
//!   echo      (default) outputs = inputs
//!   request   outputs = { "request": <the whole stdin json> }
//!   fail <n>  exit 1 on the first n runs in this working directory, then echo
//!   hang      never return (for timeout tests)
//!   hang_once never return the first run in this working directory, then echo
//!   sleep <s> wait <s> seconds, then echo
//!   garbage   print text that is not json
//!   argv ...  outputs = { "argv": <the arguments after `argv`>, "env": <$AHW_T or null> }

use std::io::Read;
use std::process::ExitCode;

const ATTEMPTS_FILE: &str = ".ahw-test-plugin-attempts";
const HUNG_FILE: &str = ".ahw-test-plugin-hung";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut stdin = String::new();
    if let Err(e) = std::io::stdin().read_to_string(&mut stdin) {
        eprintln!("ahw-test-plugin: cannot read stdin: {e}");
        return ExitCode::FAILURE;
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
        "argv" => {
            let env = std::env::var("AHW_T").ok();
            println!(
                "{}",
                serde_json::json!({ "outputs": { "argv": &args[1..], "env": env } })
            );
            return ExitCode::SUCCESS;
        }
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
