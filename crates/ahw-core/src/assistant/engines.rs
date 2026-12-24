//! What the engines of the model picker offer now (G19 items 66 to 69): the models and the
//! usage limits, asked of the installed programs themselves. No model is called for it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::models::{ModelDef, ModelKind};
use crate::ai::provider::{cli_command_for, scan_local_clis};
use crate::plugin::run_child;

/// Picker values of Antigravity are "agy:<model id>", the level included.
pub const AGY: &str = "agy:";
/// The levels of `--effort`, lowest first.
pub const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const AGY_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    /// The value of `--model`; for Antigravity without the level at its end.
    pub id: String,
    pub name: String,
    /// What the program says it is for.
    pub about: String,
    /// Lowest first; empty when the model has none.
    pub levels: Vec<String>,
    /// The full model id behind an alias.
    pub resolved: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limit {
    /// The five hours of a session, else a week.
    pub session: bool,
    /// The models it is for; empty for all of them.
    pub of: String,
    /// Percent used.
    pub used: u8,
    /// RFC 3339; empty when nothing was used.
    pub resets: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub models: Vec<Model>,
    pub limits: Vec<Limit>,
    /// When the program answered.
    pub at_ms: u64,
}

/// `assistant/engines.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Engines {
    pub claude: Info,
    pub agy: Info,
    /// The last `claude update` the app ran, and why it failed.
    pub updated_ms: u64,
    pub update_error: Option<String>,
}

fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("assistant").join("engines.json")
}

impl Engines {
    pub fn load(data_dir: &Path) -> Self {
        std::fs::read(file(data_dir))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// Only a copy of what the programs said, so a failure is not worth stopping for.
    pub fn save(&self, data_dir: &Path) {
        let bytes = serde_json::to_vec(self).expect("engines serialize");
        let _ = std::fs::create_dir_all(data_dir.join("assistant"))
            .and_then(|()| crate::store::write_atomic(&file(data_dir), &bytes));
    }
}

fn percent(v: f64) -> u8 {
    v.round().clamp(0.0, 100.0) as u8
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

/// The `models` of Claude Code's answer to `initialize`.
pub(crate) fn claude_models(hello: &Value) -> Vec<Model> {
    let list = hello["models"].as_array().map_or(&[][..], Vec::as_slice);
    list.iter()
        .filter(|m| m["value"].as_str().is_some_and(|v| !v.is_empty()))
        .map(|m| Model {
            id: text(&m["value"]),
            name: text(&m["displayName"]),
            about: text(&m["description"]),
            levels: (LEVELS.iter())
                .filter(|l| {
                    let of = m["supportedEffortLevels"].as_array();
                    of.is_some_and(|a| a.iter().any(|x| x == *l))
                })
                .map(|l| (*l).to_owned())
                .collect(),
            resolved: text(&m["resolvedModel"]),
        })
        .collect()
}

/// The limits in Claude Code's answer to `get_usage`.
pub(crate) fn claude_limits(usage: &Value) -> Vec<Limit> {
    let list = usage["rate_limits"]["limits"].as_array();
    (list.map_or(&[][..], Vec::as_slice).iter())
        .filter_map(|l| {
            let (session, scoped) = match l["kind"].as_str()? {
                "session" => (true, false),
                "weekly_all" => (false, false),
                "weekly_scoped" => (false, true),
                _ => return None,
            };
            let of = text(&l["scope"]["model"]["display_name"]);
            // One for some models only, without their name, would read as one for all.
            if scoped && of.is_empty() {
                return None;
            }
            Some(Limit {
                session,
                of,
                used: percent(l["percent"].as_f64()?),
                resets: text(&l["resets_at"]),
            })
        })
        .collect()
}

/// `agy models`: one line for each model and level, "<id>\t<name> (<level>)".
fn agy_models(stdout: &str) -> Vec<Model> {
    let mut out: Vec<Model> = Vec::new();
    for (id, name) in stdout.lines().filter_map(|l| l.split_once('\t')) {
        let (id, name) = (id.trim(), name.trim());
        let split = (id.rsplit_once('-')).filter(|(_, level)| LEVELS.contains(level));
        let Some((family, level)) = split else {
            out.push(Model {
                id: id.to_owned(),
                name: name.to_owned(),
                ..Model::default()
            });
            continue;
        };
        if let Some(m) = out.iter_mut().find(|m| m.id == family) {
            m.levels.push(level.to_owned());
        } else {
            out.push(Model {
                id: family.to_owned(),
                name: (name.rsplit_once(" (")).map_or(name, |(n, _)| n).to_owned(),
                levels: vec![level.to_owned()],
                ..Model::default()
            });
        }
    }
    for m in &mut out {
        m.levels.sort_by_key(|l| LEVELS.iter().position(|x| x == l));
    }
    out
}

/// `agy usage`: "<models>\t<window>\t<percent left>\t<reset>".
fn agy_limits(stdout: &str) -> Vec<Limit> {
    (stdout.lines())
        .filter_map(|line| {
            let mut cells = line.split('\t').map(str::trim);
            let (of, window, left) = (cells.next()?, cells.next()?, cells.next()?);
            let left: f64 = left.strip_suffix('%')?.trim().parse().ok()?;
            Some(Limit {
                session: window.starts_with("Five Hour"),
                of: of
                    .trim_end_matches(" models")
                    .trim_end_matches(" Models")
                    .to_owned(),
                used: percent(100.0 - left),
                resets: cells.next().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// The command line of the installed Antigravity CLI, followed by `args`.
fn agy_command(args: &str) -> Option<String> {
    let found = scan_local_clis().into_iter().find(|c| c.command == "agy")?;
    let path = found.path?;
    Some(cli_command_for(
        &format!("agy {args}"),
        Some(&path),
        found.on_path,
    ))
}

fn agy_says(word: &str) -> Result<String, String> {
    let found = scan_local_clis().into_iter().find(|c| c.command == "agy");
    let program = found
        .and_then(|c| c.path)
        .ok_or("Máy này chưa có Antigravity CLI (agy)")?;
    let none: [(&str, &str); 0] = [];
    let (status, stdout, stderr) = run_child(
        &program.to_string_lossy(),
        &[word.to_owned()],
        none,
        &std::env::temp_dir(),
        String::new(),
        AGY_TIMEOUT,
    )?;
    match status {
        Ok(s) if s.success() => Ok(stdout),
        Ok(s) => Err(format!("`agy {word}` thoát với {s}. {}", stderr.trim())),
        Err(e) => Err(format!("`agy {word}`: {e}")),
    }
}

/// Asks the Antigravity CLI. A failure to tell the limits leaves them empty.
pub fn ask_agy(at_ms: u64) -> Result<Info, String> {
    let models = agy_models(&agy_says("models")?);
    if models.is_empty() {
        return Err("Antigravity CLI không trả danh sách model".into());
    }
    Ok(Info {
        models,
        limits: agy_says("usage").map_or_else(|_| Vec::new(), |out| agy_limits(&out)),
        at_ms,
    })
}

/// The model of a picker value "agy:<model id>", run like the CLI models of the Model page.
pub fn agy_def(value: &str) -> Option<ModelDef> {
    let id = value.strip_prefix(AGY)?;
    // It goes into a command line.
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_');
    if id.is_empty() || !id.chars().all(plain) {
        return None;
    }
    Some(ModelDef {
        id: value.to_owned(),
        name: id.to_owned(),
        kind: ModelKind::Cli,
        model_id: id.to_owned(),
        endpoint: agy_command(&format!("--output-format json --model {id}"))
            .unwrap_or_else(|| format!("agy --output-format json --model {id}")),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: if id.starts_with("gemini") {
            1_000_000
        } else {
            200_000
        },
        max_parallel: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_code_says_its_models_and_limits() {
        let models = claude_models(&json!({"models": [
            {"value": "opus", "displayName": "Opus 5.6", "resolvedModel": "claude-opus-5-6",
                "supportedEffortLevels": ["max", "low", "medium"], "description": "For work"},
            {"value": "claude-haiku-4-5-20251001", "displayName": "Haiku 4.5"},
            {"displayName": "no value"},
        ]}));
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].levels, ["low", "medium", "max"]);
        assert_eq!(models[0].resolved, "claude-opus-5-6");
        assert!(models[1].levels.is_empty());
        let limits = claude_limits(&json!({"rate_limits": {"limits": [
            {"kind": "session", "percent": 20, "resets_at": "2026-12-24T14:40:00Z", "scope": null},
            {"kind": "weekly_all", "percent": 39.6, "resets_at": "2026-12-25T14:00:00Z"},
            {"kind": "weekly_scoped", "percent": 14, "scope": {"model": {"display_name": "Fable"}}},
            {"kind": "weekly_scoped", "percent": 99},
            {"kind": "new_kind", "percent": 1},
        ]}}));
        let seen: Vec<_> = (limits.iter())
            .map(|l| (l.session, l.of.as_str(), l.used))
            .collect();
        assert_eq!(
            seen,
            [(true, "", 20), (false, "", 40), (false, "Fable", 14)]
        );
        // An older one says neither.
        assert!(claude_models(&Value::Null).is_empty() && claude_limits(&Value::Null).is_empty());
    }

    #[test]
    fn antigravity_says_its_models_and_limits() {
        let models = agy_models(
            "Fetching available models...\n\
             gemini-4-neon-high\tGemini Neon (High)\ngemini-4-neon-xhigh\tGemini Neon (XHigh)\n\
             gemini-4-neon-low\tGemini Neon (Low)\ngemini-pro-orchestrator\tOrchestrator (Carbon)\n",
        );
        assert_eq!(models.len(), 2);
        assert_eq!(
            (models[0].id.as_str(), models[0].name.as_str()),
            ("gemini-4-neon", "Gemini Neon")
        );
        assert_eq!(models[0].levels, ["low", "high", "xhigh"]);
        assert_eq!(models[1].name, "Orchestrator (Carbon)");
        assert!(models[1].levels.is_empty());
        let limits = agy_limits(
            "Gemini Models\tWeekly Limit Remaining\t22%\t2026-12-28T03:17:53Z\n\
             Claude and GPT models\tFive Hour Limit Remaining\t100%\t\nnoise\n",
        );
        assert_eq!(limits.len(), 2);
        assert_eq!(
            (limits[0].of.as_str(), limits[0].used, limits[0].session),
            ("Gemini", 78, false)
        );
        assert_eq!(
            (limits[1].of.as_str(), limits[1].used, limits[1].session),
            ("Claude and GPT", 0, true)
        );
    }

    #[test]
    #[ignore = "asks the Claude Code and the Antigravity CLI of this machine; run by hand after they change"]
    fn the_installed_programs_answer() {
        let program = crate::claude::find().expect("claude is installed");
        let cli = std::sync::Arc::new(crate::claude::SystemCli::new(program));
        for info in [crate::claude::ask(cli, 1), ask_agy(1)] {
            let info = info.unwrap();
            println!("{info:#?}");
            assert!(!info.models.is_empty() && !info.limits.is_empty());
        }
        // One short turn, through the command line the picker makes.
        let def = agy_def("agy:gemini-helium-low").unwrap();
        let provider = crate::ai::provider_for(None, &def, &std::env::temp_dir()).unwrap();
        let reply = provider.complete(&crate::ai::provider::Request {
            system: String::new(),
            messages: vec![crate::ai::provider::Message::User(
                "Answer with the word OK only.".into(),
            )],
            tools: Vec::new(),
            timeout: Duration::from_secs(120),
        });
        println!("{reply:?}");
        assert!(reply.unwrap().text.contains("OK"));
    }

    #[test]
    fn a_picker_value_of_antigravity_becomes_a_model() {
        let def = agy_def("agy:gemini-4-neon-high").unwrap();
        assert!(
            def.endpoint
                .ends_with("--output-format json --model gemini-4-neon-high")
        );
        assert_eq!(def.kind, ModelKind::Cli);
        for bad in ["agy:", "agy:x --dangerously-skip-permissions", "m1"] {
            assert!(agy_def(bad).is_none(), "{bad}");
        }
    }
}
