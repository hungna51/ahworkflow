//! G5b P4: a plugin's block and tool processes get its settings as `AHW_SETTING_<KEY>`
//! (PL-13); a `secret` setting lives in the key store only and never reaches a file or
//! a log (PL-14).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::ai::tool::{self, Grant};
use ahw_core::context::{Context, Registration};
use ahw_core::plugin::{SettingDecl, load_info};
use ahw_core::plugin_settings::{load_values, save_value, secret_name};
use ahw_core::registry::{self, RunInput};
use ahw_core::secrets::{self, MemStore, SecretStore};
use serde_json::{Map, Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const KEY: &str = "sk-test-9f8e7d6c5b4a";

/// `plugins/<name>` with a block `<name>-b` and a tool `<name>-t` that report their
/// `AHW_SETTING_*` variables, plus `settings` (toml `[[setting]]` tables).
fn plugin(data: &Path, name: &str, settings: &str) -> PathBuf {
    let dir = data.join("plugins").join(name);
    fs::create_dir_all(&dir).unwrap();
    let toml = format!(
        "[[block]]\nkind = \"{name}-b\"\ncommand = ['{PLUGIN}', 'settings']\n\n\
         [[block]]\nkind = \"{name}-fail\"\ncommand = ['{PLUGIN}', 'settings', 'fail']\n\n\
         [[tool]]\nname = \"{name}-t\"\ndescription = \"d\"\nlevel = \"read\"\n\
         command = ['{PLUGIN}', 'settings']\n\n{settings}"
    );
    fs::write(dir.join("plugin.toml"), toml).unwrap();
    dir
}

const MOT: &str = r#"
[[setting]]
key = "so_dong"
label = "Số dòng"
kind = "number"
default = 10

[[setting]]
key = "bat"
label = "Bật"
kind = "bool"
default = true

[[setting]]
key = "ten"
label = "Tên"
kind = "text"
"#;

const HAI: &str = r#"
[[setting]]
key = "ten"
label = "Tên"
kind = "text"
"#;

const SECRET: &str = r#"
[[setting]]
key = "api_key"
label = "Khóa API"
kind = "secret"
"#;

struct Rig {
    data: tempfile::TempDir,
    ctx: Context,
    _regs: Vec<Registration>,
}

impl Rig {
    fn new(plugins: &[(&str, &str)], store: Option<Arc<dyn SecretStore>>) -> (Self, Vec<Loaded>) {
        let data = tempfile::tempdir().unwrap();
        let ctx = Context::new();
        let mut regs = Vec::new();
        if let Some(s) = store {
            regs.push(secrets::provide(&ctx, s));
        }
        let mut loaded = Vec::new();
        for (name, settings) in plugins {
            let dir = plugin(data.path(), name, settings);
            let l = load_info(&ctx, &dir).unwrap();
            regs.extend(l.regs);
            loaded.push(Loaded {
                dir,
                decls: l.info.settings,
            });
        }
        (
            Rig {
                data,
                ctx,
                _regs: regs,
            },
            loaded,
        )
    }

    fn workspace(&self, job: &str) -> PathBuf {
        let ws = self.data.path().join("workflows/w/workspaces/b").join(job);
        fs::create_dir_all(&ws).unwrap();
        ws
    }

    fn block(&self, kind: &str, job: &str) -> Result<Map<String, Value>, String> {
        let ty = registry::get(&self.ctx, kind).unwrap();
        let ws = self.workspace(job);
        (ty.run)(&RunInput {
            job,
            workspace: &ws,
            config: &ty.config,
            inputs: &Map::new(),
        })
    }

    fn tool(&self, name: &str, job: &str) -> Value {
        let names = [name.to_owned()];
        let grant = Grant {
            tools: &names,
            allow_irreversible: &[],
        };
        tool::call(
            &self.ctx,
            name,
            &json!({}),
            &grant,
            &self.workspace(job),
            job,
        )
        .unwrap()
    }
}

struct Loaded {
    dir: PathBuf,
    decls: Vec<SettingDecl>,
}

fn block_env(out: &Map<String, Value>) -> Value {
    out["settings"].clone()
}

#[test]
fn pl13_block_and_tool_get_their_own_plugin_settings() {
    let (rig, p) = Rig::new(&[("mot", MOT), ("hai", HAI)], None);
    save_value(&p[0].dir, &p[0].decls, "ten", &json!("Đơn A"), None).unwrap();
    let want = json!({
        "AHW_SETTING_SO_DONG": "10",
        "AHW_SETTING_BAT": "1",
        "AHW_SETTING_TEN": "Đơn A",
    });
    assert_eq!(block_env(&rig.block("mot-b", "j1").unwrap()), want);
    assert_eq!(rig.tool("mot-t", "j2")["settings"], want);
    // `hai` has a `ten` of its own, never saved and with no default: nothing of `mot`.
    assert_eq!(block_env(&rig.block("hai-b", "j3").unwrap()), json!({}));
    assert_eq!(rig.tool("hai-t", "j4")["settings"], json!({}));
}

#[test]
fn pl13_a_changed_value_reaches_the_next_run_without_a_reload() {
    let (rig, p) = Rig::new(&[("mot", MOT)], None);
    assert_eq!(
        block_env(&rig.block("mot-b", "j1").unwrap())["AHW_SETTING_BAT"],
        "1"
    );
    save_value(&p[0].dir, &p[0].decls, "bat", &json!(false), None).unwrap();
    save_value(&p[0].dir, &p[0].decls, "so_dong", &json!(42), None).unwrap();
    let env = block_env(&rig.block("mot-b", "j2").unwrap());
    assert_eq!(env["AHW_SETTING_BAT"], "0");
    assert_eq!(env["AHW_SETTING_SO_DONG"], "42");
    assert_eq!(rig.tool("mot-t", "j3")["settings"]["AHW_SETTING_BAT"], "0");
}

/// Every file under `dir` that holds `needle`.
fn files_with(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut hits = Vec::new();
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            hits.extend(files_with(&p, needle));
        } else if String::from_utf8_lossy(&fs::read(&p).unwrap()).contains(needle) {
            hits.push(p);
        }
    }
    hits
}

#[test]
fn pl14_a_secret_lives_in_the_store_reaches_the_process_and_never_a_file_or_log() {
    let store: Arc<dyn SecretStore> = Arc::new(MemStore::default());
    let (rig, p) = Rig::new(&[("mot", SECRET)], Some(Arc::clone(&store)));
    let (dir, decls) = (&p[0].dir, &p[0].decls);
    save_value(dir, decls, "api_key", &json!(KEY), Some(&*store)).unwrap();
    assert_eq!(
        store
            .get(&secret_name("mot", "api_key"))
            .unwrap()
            .as_deref(),
        Some(KEY)
    );
    assert_eq!(load_values(dir, decls).get("api_key"), None);
    assert!(files_with(rig.data.path(), KEY).is_empty());

    // The process got it: it reports the value reversed, and the plain copy is hidden.
    let out = rig.block("mot-b", "j1").unwrap();
    let reversed: String = KEY.chars().rev().collect();
    assert_eq!(out["reversed"]["AHW_SETTING_API_KEY"], json!(reversed));
    assert_eq!(out["settings"]["AHW_SETTING_API_KEY"], "***");

    // A failing run that echoes the key on stderr: the error and every log hold `***`.
    let err = rig.block("mot-fail", "j2").unwrap_err();
    assert!(!err.contains(KEY) && err.contains("***"), "{err}");
    let run_log = fs::read_to_string(rig.workspace("j2").join("run.log")).unwrap();
    assert!(run_log.contains("AHW_SETTING_API_KEY=***"), "{run_log}");
    let hits = files_with(rig.data.path(), KEY);
    assert!(hits.is_empty(), "the key is in {hits:?}");
}

#[test]
fn pl14_a_secret_without_a_key_store_is_refused() {
    let (rig, p) = Rig::new(&[("mot", SECRET)], None);
    let err = save_value(&p[0].dir, &p[0].decls, "api_key", &json!(KEY), None).unwrap_err();
    assert!(err.contains("api_key") && !err.contains(KEY), "{err}");
    assert!(files_with(rig.data.path(), KEY).is_empty());
}
