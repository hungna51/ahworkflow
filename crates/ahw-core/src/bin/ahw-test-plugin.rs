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
//!   tab don|...     with a `teams.json` in the working directory: the Teams plugin with its orders,
//!             views, tags and Auto rules in that file (see `teams`)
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

/// `{orders: [{id, cells: {TT, ...}, files: [], messages: []}], views, default, tags, auto, fail}`;
/// `calls.jsonl` gets every call that writes.
const TEAMS_FILE: &str = "teams.json";

/// A Teams plugin that keeps everything in one file, for the tools of the assistant (G22 part 2).
fn teams(args: &[String], stdin: &serde_json::Value) -> ExitCode {
    use serde_json::{Value, json};
    let file = std::path::Path::new(TEAMS_FILE);
    let read = std::fs::read_to_string(file).unwrap_or_default();
    let mut all: Value = serde_json::from_str(&read).expect("teams.json");
    let before = all.clone();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let answer = teams_answer(&words, stdin, &mut all);
    if all != before {
        std::fs::write(file, serde_json::to_string_pretty(&all).expect("json")).expect("write");
        let line = json!({ "args": args, "stdin": stdin }).to_string() + "\n";
        let log = (std::fs::OpenOptions::new().create(true).append(true)).open("calls.jsonl");
        std::io::Write::write_all(&mut log.expect("log"), line.as_bytes()).expect("log");
    }
    match answer {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

const TEAMS_COLS: [(&str, &str, &str); 5] = [
    ("Title", "Mã đơn", "text"),
    ("TT", "Trạng thái", "choice"),
    ("HAN", "Hạn", "date"),
    ("GC", "Ghi chú", "text"),
    ("PT", "Phụ trách", "person"),
];

fn teams_answer(
    words: &[&str],
    stdin: &serde_json::Value,
    all: &mut serde_json::Value,
) -> Result<serde_json::Value, String> {
    use serde_json::{Value, json};
    const SOURCE: &str = "Đơn thử";
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let named = |l: &Value, name: &Value| {
        (l.as_array().into_iter().flatten()).position(|v| &v["ten"] == name && !name.is_null())
    };
    let default = all["default"].as_str().unwrap_or("ALL").to_owned();
    let views = |all: &Value| {
        let default = all["default"].as_str().unwrap_or("ALL");
        let first = json!({ "ten": "ALL", "co_san": true, "ba": {"nhom": [], "sap_xep": null, "loc": {}}, "mau": all["colors"].as_array().cloned().unwrap_or_default() });
        let mut out = vec![first];
        out.extend(list(&all["views"]));
        for v in &mut out {
            v["mac_dinh"] = json!(v["ten"] == default);
        }
        out
    };
    let mut cols = TEAMS_COLS;
    if all["reversed"] == json!(true) {
        cols.reverse();
    }
    match words {
        ["don"] => {
            let q = &stdin["truy_van"];
            let wanted = |o: &Value| {
                let by_id = (q["ids"].as_array()).is_none_or(|ids| ids.contains(&o["id"]));
                let by_col = (q["loc"].as_object().into_iter().flatten())
                    .all(|(c, w)| w.as_array().is_none_or(|w| w.contains(&o["cells"][c])));
                let text = q["tim"]["chuoi"].as_str().unwrap_or_default();
                by_id && by_col && o["cells"].to_string().contains(text)
            };
            let rows: Vec<Value> = (list(&all["orders"]).iter())
                .filter(|o| wanted(o))
                .map(|o| {
                    let cells = cols.map(|(c, ..)| o["cells"][c].as_str().unwrap_or("").to_owned());
                    json!({ "id": o["id"], "cells": cells })
                })
                .collect();
            let col = |(n, l, k): (&str, &str, &str)| {
                let choices = if k == "choice" {
                    json!([{ "gia_tri": "Mới" }, { "gia_tri": "Đang làm" }, { "gia_tri": "Xong" }])
                } else {
                    json!([])
                };
                json!({ "ten": n, "ten_hien": l, "kieu": k, "nhieu": false, "lua_chon": choices })
            };
            Ok(
                json!({ "view": "bang_don", "nguon": SOURCE, "nguon_ds": [{ "ten": SOURCE }],
                "che_do_xem": q["che_do_xem"].as_str().unwrap_or(&default), "ds_che_do_xem": views(all),
                "ap_dung": { "nhom": q["nhom"].as_array().cloned().unwrap_or_default(),
                    "sap_xep": q["sap_xep"], "loc": q["loc"].as_object().cloned().unwrap_or_default() },
                "cot": cols.map(col), "columns": cols.map(|c| c.1), "tong": rows.len(), "dong": rows }),
            )
        }
        ["cua-so-don", "dang-dung"] => Ok(json!({ "tai_khoan": "AI (giả)", "tai_khoan_id": "ai" })),
        ["cua-so-don", what] => {
            let at = (list(&all["orders"]).iter()).position(|o| o["id"] == stdin["don"]);
            let o = &mut all["orders"][at.ok_or("Không có đơn này.")?];
            match *what {
                "doc" => {
                    let field = |(n, l, k): (&str, &str, &str)| {
                        let mut f = json!({ "name": n, "label": l, "kind": k, "editable": n != "Title", "required": n == "TT" });
                        if !o["cells"][n].is_null() {
                            f["value"] = o["cells"][n].clone();
                        }
                        f
                    };
                    Ok(
                        json!({ "lenh": "doc", "nguon": SOURCE, "tai_khoan": "AI (giả)",
                        "don": { "id": o["id"], "ma": o["cells"]["Title"] },
                        "form": { "groups": [{ "title": "", "fields": TEAMS_COLS.map(field) }] },
                        "tab": [{ "ten": "ai", "nhan": "AI", "khung": "job", "sau": "chat", "ma_don": o["cells"]["Title"] }],
                        "cot": [], "quyen": { "sua": true, "loi": null } }),
                    )
                }
                "luu" => {
                    let cells = stdin["cot"].as_object().cloned().unwrap_or_default();
                    for (c, v) in &cells {
                        o["cells"][c] = v.clone();
                    }
                    let done: Vec<&String> = cells.keys().collect();
                    Ok(json!({ "lenh": "luu", "da_sua": done, "tai_khoan": "AI (giả)" }))
                }
                "tep-ds" => {
                    let files: Vec<Value> = (list(&o["files"]).iter())
                        .map(|f| json!({ "ten": f, "duong_dan": format!("/s/{}", f.as_str().unwrap_or("")), "co": 5 }))
                        .collect();
                    Ok(json!({ "lenh": "tep-ds", "tep": files }))
                }
                "tep-xoa" => {
                    let mut files = list(&o["files"]);
                    files.retain(|f| *f != stdin["ten"]);
                    o["files"] = json!(files);
                    Ok(json!({ "lenh": "tep-xoa" }))
                }
                "tep-mo" => {
                    let name = stdin["duong_dan"].as_str().unwrap_or("").replace("/s/", "");
                    let path = std::env::current_dir().unwrap_or_default().join(name);
                    std::fs::write(&path, "tệp giả").map_err(|e| e.to_string())?;
                    Ok(json!({ "lenh": "tep-mo", "duong_dan_may": path }))
                }
                "chat-doc" => Ok(
                    json!({ "lenh": "chat-doc", "toi": { "id": "ai", "ten": "AI (giả)" }, "bo_cam_xuc": [],
                    "chuoi": [{ "id": "c1", "kenh": "k", "cot": "x", "tin": list(&o["messages"]) }] }),
                ),
                "chat-gui" => {
                    let mut all = list(&o["messages"]);
                    all.push(json!({ "id": format!("m{}", all.len() + 1), "noi_dung": stdin["noi_dung"],
                        "nguoi": "AI (giả)", "la_toi": true, "goc_id": "c1", "tep": [], "anh": [], "the": [],
                        "nhac": stdin["tag"], "cam_xuc": [], "luc": "2026-12-25T05:00:00Z" }));
                    o["messages"] = json!(all);
                    Ok(
                        json!({ "lenh": "chat-gui", "chuoi": "c1", "tao_chuoi_moi": false, "tai_khoan": "AI (giả)" }),
                    )
                }
                "chat-cam-xuc" => {
                    o["hearts"] = json!([stdin["tin"], stdin["bat"]]);
                    Ok(json!({ "lenh": "chat-cam-xuc" }))
                }
                _ => Err("Plugin giả không có lệnh này.".into()),
            }
        }
        ["sua-nhieu"] => {
            let (mut done, mut failed) = (vec![], vec![]);
            for o in all["orders"].as_array_mut().into_iter().flatten() {
                if !list(&stdin["ids"]).contains(&o["id"]) {
                    continue;
                }
                if o["locked"] == json!(true) {
                    failed.push(json!({ "id": o["id"], "ly_do": "Không có quyền sửa đơn này" }));
                    continue;
                }
                for (c, v) in stdin["o"].as_object().into_iter().flatten() {
                    o["cells"][c] = v.clone();
                }
                done.push(o["id"].clone());
            }
            Ok(
                json!({ "view": "sua_nhieu", "nguon": SOURCE, "tai_khoan": "AI (giả)", "da_sua": done, "loi": failed }),
            )
        }
        ["che-do-xem-luu"] => {
            let (op, name) = (stdin["thao_tac"].as_str().unwrap_or(""), &stdin["ten"]);
            let at = named(&all["views"], name);
            let known = || at.ok_or_else(|| format!("Không có chế độ xem {name}."));
            let mut list = list(&all["views"]);
            match op {
                "ds" => {}
                "luu" if at.is_some() => return Err(format!("Đã có chế độ xem {name}.")),
                "luu" => list.push(json!({ "ten": name, "co_san": false, "ba": stdin["truy_van"], "mau": stdin["mau"].as_array().cloned().unwrap_or_default() })),
                "ghi_de" => list[known()?]["ba"] = stdin["truy_van"].clone(),
                "doi_ten" => list[known()?]["ten"] = stdin["ten_moi"].clone(),
                "xoa" => {
                    list.remove(known()?);
                    if *name == default {
                        all["default"] = json!("ALL");
                    }
                }
                "mac_dinh" => {
                    known()?;
                    all["default"] = name.clone();
                }
                "bo_mac_dinh" => all["default"] = json!("ALL"),
                "mau_ghi" if name == "ALL" => all["colors"] = stdin["mau"].clone(),
                "mau_ghi" => list[known()?]["mau"] = stdin["mau"].clone(),
                _ => return Err(format!("Thao tác `{op}` không có")),
            }
            all["views"] = json!(list);
            Ok(
                json!({ "view": "che_do_xem", "nguon": SOURCE, "ds_che_do_xem": views(all), "thong_bao": "Xong." }),
            )
        }
        ["tag"] => {
            let (op, name) = (stdin["thao_tac"].as_str().unwrap_or(""), &stdin["ten"]);
            let at = named(&all["tags"], name);
            let known = || at.ok_or_else(|| format!("Không có tag {name}."));
            let mut list = list(&all["tags"]);
            let mut counts = json!({});
            match op {
                "ds" => {}
                "dem" => counts = json!({ "Tất cả": 3 }),
                "tao" => {
                    let loc = stdin["loc"].as_object().cloned().unwrap_or_default();
                    let (col, want) = loc.iter().next().ok_or("Tag cần một cột.")?;
                    let mut t =
                        json!({ "ten": name, "cot": col, "mau": stdin["mau"], "mac_dinh": false });
                    match &want["tuong_doi"] {
                        Value::Null => t["gia_tri"] = want.clone(),
                        rel => t["tuong_doi"] = rel.clone(),
                    }
                    list.push(t);
                }
                "sua" => {
                    let t = &mut list[known()?];
                    for (from, to) in [("ten_moi", "ten"), ("mau", "mau")] {
                        if !stdin[from].is_null() {
                            t[to] = stdin[from].clone();
                        }
                    }
                }
                "an" => {
                    list.remove(known()?);
                }
                "thu-tu" => list.sort_by_key(|t| {
                    let at =
                        |n: &Value| (name.as_array().into_iter().flatten()).position(|x| x == n);
                    at(&t["ten"]).unwrap_or(usize::MAX)
                }),
                _ => return Err(format!("Thao tác `{op}` không có")),
            }
            all["tags"] = json!(list);
            Ok(
                json!({ "view": "tag_ds", "nguon": SOURCE, "tag": list, "an": 0, "bang_mau": ["#F2C94C", "#6FCF97"],
                "dem": counts, "thong_bao": "Xong.", "ghi_chu": [] }),
            )
        }
        ["auto"] => {
            let (op, name) = (stdin["thao_tac"].as_str().unwrap_or(""), &stdin["ten"]);
            let at = named(&all["auto"], name);
            let known = || at.ok_or_else(|| format!("Không có quy tắc Auto {name}."));
            let rule = || {
                let said = stdin["quy_tac"].as_str().unwrap_or_default();
                let rule: Value = serde_json::from_str(said).map_err(|e| e.to_string())?;
                if rule["khi"].is_null() {
                    return Err("Quy tắc thiếu `khi`.".to_owned());
                }
                Ok(rule)
            };
            let mut list = list(&all["auto"]);
            match op {
                "ds" | "chay_den_han" => {}
                "kiem" => {
                    rule()?;
                }
                "them" => {
                    let rule = rule()?;
                    list.push(
                        json!({ "ten": rule["ten"], "bat": false, "quy_tac": rule, "lich_su": [] }),
                    );
                }
                "sua" => {
                    let (rule, t) = (rule()?, &mut list[known()?]);
                    t["ten"] = rule["ten"].clone();
                    t["quy_tac"] = rule;
                }
                "bat" => list[known()?]["bat"] = stdin["bat"].clone(),
                "xoa" => {
                    list.remove(known()?);
                }
                "chay_thu" => {
                    known()?;
                }
                "chay" => list[known()?]["lich_su"] = json!([{ "luc": "2026-12-25T05:00:00Z" }]),
                _ => return Err(format!("Thao tác `{op}` không có")),
            }
            all["auto"] = json!(list);
            Ok(
                json!({ "view": "auto_ds", "nguon": SOURCE, "auto": list, "ghi_chu": [], "thong_bao": "Xong.",
                "du_kien": [], "thong_bao_app": [], "workflow_goi": [] }),
            )
        }
        ["tai-khoan"] => Ok(json!({ "tai_khoan": "AI", "mot_lan": true })),
        _ => Err("Plugin giả không có lệnh này.".into()),
    }
}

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

    if args.first().map(String::as_str) == Some("tab") && std::path::Path::new(TEAMS_FILE).exists()
    {
        return teams(&args[1..], &request);
    }

    let hung_before = std::path::Path::new(HUNG_FILE).exists();
    match args.first().map(String::as_str).unwrap_or("echo") {
        "echo" => {}
        // What a tool got: its inputs and its plugin's settings (G30).
        "echo-env" => {
            let settings: serde_json::Map<_, _> = settings().map(|(k, v)| (k, v.into())).collect();
            let seen = serde_json::json!({ "inputs": request["inputs"], "settings": settings });
            println!("{}", serde_json::json!({ "outputs": { "result": seen } }));
            return ExitCode::SUCCESS;
        }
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
