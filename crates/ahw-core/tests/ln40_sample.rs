//! G7: the listening sample plugin `plugins-mau/nghe-mau/` loads, watches a folder, parks a
//! job at its wait module, resumes on `<key>.ok`, and exits cleanly when the engine stops.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::host::Host;
use ahw_core::plugin::{self, load_info};
use ahw_core::plugin_settings::save_value;
use ahw_core::registry;
use serde_json::{Value, json};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;

fn sample() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins-mau/nghe-mau")
}

fn python_works() -> bool {
    Command::new("python")
        .args([
            "-c",
            "import sys; sys.stdin.reconfigure(encoding='utf-8'); sys.stdout.reconfigure(encoding='utf-8')",
        ])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    rig::tree(dir)
        .into_iter()
        .filter(|p| dir.join(p).is_file())
        .map(|p| {
            let bytes = fs::read(dir.join(&p)).unwrap();
            (p, bytes)
        })
        .collect()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

fn jobs_at(wf: &Path, block: &str) -> Vec<String> {
    let mut jobs: Vec<String> = fs::read_dir(wf.join("workspaces").join(block))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    jobs.sort();
    jobs
}

fn parse_pid(log: &str) -> Option<u64> {
    log.split_whitespace()
        .find_map(|tok| tok.strip_prefix("pid="))
        .and_then(|s| s.parse().ok())
}

#[test]
fn ln_40_manifest_declares_listener_source_wait_and_config() {
    let ctx = Context::new();
    let loaded = load_info(&ctx, &sample()).unwrap();
    let info = &loaded.info;
    assert_eq!(
        info.listen.as_deref(),
        Some(
            &[
                "python".to_owned(),
                "nghe_mau.py".to_owned(),
                "listen".to_owned()
            ][..]
        )
    );
    assert!(plugin::listen_of(&ctx, "nghe-mau").is_some());
    let setting_keys: Vec<_> = info.settings.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(setting_keys, ["thu_muc"]);

    let nguon = plugin::block_meta(&ctx, "nghe_mau_tep_moi").unwrap();
    assert!((nguon.source, nguon.wait) == (true, false));
    assert_eq!(nguon.keys, ["duoi"]);
    assert_eq!(
        registry::get(&ctx, "nghe_mau_tep_moi")
            .unwrap()
            .config
            .get("duoi"),
        Some(&json!(""))
    );

    let cho = plugin::block_meta(&ctx, "nghe_mau_cho_duyet").unwrap();
    assert!((cho.source, cho.wait) == (false, true));
}

#[test]
fn ln_40_sample_watches_folder_parks_and_resumes_with_ok() {
    if !python_works() {
        println!(
            "skipping ln_40_sample_watches_folder_parks_and_resumes_with_ok: python unavailable"
        );
        return;
    }

    let before = snapshot(&sample());
    let tmp = tempfile::tempdir().unwrap();
    let plugin_dir = tmp.path().join("plugins/nghe-mau");
    copy(&sample(), &plugin_dir);
    let watch_dir = tmp.path().join("watch");
    fs::create_dir_all(&watch_dir).unwrap();
    fs::write(watch_dir.join("co_san.txt"), "existing").unwrap();

    let ctx = Context::new();
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let loaded = load_info(&ctx, &plugin_dir).unwrap();
    save_value(
        &plugin_dir,
        &loaded.info.settings,
        "thu_muc",
        &json!(watch_dir.to_string_lossy()),
        None,
    )
    .unwrap();
    drop(loaded);
    let _loaded = load_info(&ctx, &plugin_dir).unwrap();

    let wf = tmp.path().join("wf");
    fs::create_dir_all(&wf).unwrap();
    let blocks = json!([
        {
            "id": "nguon",
            "kind": "nghe_mau_tep_moi",
            "config": { "duoi": ".txt" },
            "outputs": [
                { "name": "ten", "type": "json" },
                { "name": "tep", "type": "file" }
            ]
        },
        {
            "id": "cho",
            "kind": "nghe_mau_cho_duyet",
            "inputs": [{ "name": "in", "type": "json" }],
            "outputs": [{ "name": "out", "type": "json" }]
        }
    ]);
    let wires = json!([{ "from": "nguon.ten", "to": "cho.in" }]);
    fs::write(
        wf.join("workflow.json"),
        json!({ "schema_version": 1, "blocks": blocks, "wires": wires }).to_string(),
    )
    .unwrap();

    let host = Host::new(&wf, ctx);
    host.start().unwrap();

    let log_path = wf.join("runs/listen/nghe-mau.log");
    rig::wait_until("listener to start watching", || {
        let text = fs::read_to_string(&log_path).unwrap_or_default();
        text.contains("watching") && parse_pid(&text).is_some()
    });
    let pid = parse_pid(&fs::read_to_string(&log_path).unwrap()).unwrap();
    assert!(rig::alive(pid));

    // Pre-existing files must not create a job, even after a full 2-second poll cycle.
    std::thread::sleep(Duration::from_millis(2300));
    assert!(jobs_at(&wf, "nguon").is_empty());

    // A new `.txt` file creates one job at the source module and parks it at the wait module.
    fs::write(watch_dir.join("moi.txt"), "noi dung moi").unwrap();
    rig::wait_until("new file job to park at cho", || {
        let jobs = jobs_at(&wf, "nguon");
        jobs.len() == 1
            && wf
                .join("state/parked/cho")
                .join(format!("{}.json", jobs[0]))
                .exists()
    });
    let job = jobs_at(&wf, "nguon").remove(0);
    let ten: Value = serde_json::from_slice(
        &fs::read(wf.join(format!("workspaces/cho/{job}/in/in/value.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(ten, json!("moi.txt"));
    assert_eq!(
        fs::read_to_string(wf.join(format!("workspaces/nguon/{job}/in/tep/moi.txt"))).unwrap(),
        "noi dung moi"
    );

    // Writing `<key>.ok` resumes the parked job with `{"duyet": true}` on `out`.
    fs::write(watch_dir.join(format!("{job}.ok")), "ok").unwrap();
    rig::wait_until("parked job to finish at cho", || {
        wf.join(format!("workspaces/cho/{job}/done.json")).exists()
    });
    assert!(
        !wf.join(format!("state/parked/cho/{job}.json")).exists(),
        "job must leave the wait module"
    );
    let out: Value = serde_json::from_slice(
        &fs::read(wf.join(format!("workspaces/cho/{job}/out/out/value.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(out, json!({ "duyet": true }));
    assert_eq!(jobs_at(&wf, "nguon").len(), 1);

    host.stop().unwrap();
    assert!(!rig::alive(pid), "python listener must stop with engine");
    assert_eq!(snapshot(&sample()), before);
}
