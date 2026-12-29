//! `ahw` command line. G1 subcommands grow here.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ahw_core::actions::{self, ActionLog, Filter};
use ahw_core::ai::keep::Clock;
use ahw_core::ai::models::{self, ModelDef, ModelKind, Models};
use ahw_core::ai::{limits, skill};
use ahw_core::command::{
    Editor, KeySource, add_model_as, delete_key_as, install_plugin_as, key_status, list_models,
    purge_as, record_replace_error, remove_model_and_key_as, remove_plugin_as, replace_plugin_as,
    set_key_as, set_plugin_enabled_as,
};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::{Actor, Engine, EngineError};
use ahw_core::model::Workflow;
use ahw_core::plugins::{PluginManager, ReplaceReport, Status as PluginStatus, StoreKeys};
use ahw_core::types::PortTypes;
use ahw_core::{plugin, registry};

const USAGE: &str = "usage:
  ahw validate <workflow>
  ahw trigger <workflow> <block> [--text <text>] [--file <path>] [--ma-don <order>]
  ahw pause-don <workflow> <order>   (the order's job stops at its next block)
  ahw resume-don <workflow> <order>
  ahw don <workflow> <order>         (prints state/don/<order>.json)
  ahw step <workflow>
  ahw run <workflow>
  ahw pause <workflow> <block>
  ahw resume <workflow> <block>
  ahw job <workflow> <job>
  ahw pending <workflow>
  ahw status <workflow>            (jobs waiting for a plugin: block, job, reason)
  ahw approve <workflow> <block> <job>
  ahw reject <workflow> <block> <job> [--reason <text>]
  ahw cancel <workflow> <job>
  ahw conversations <workflow> [list]      (the kept conversations of the workflow)
  ahw conversations <workflow> delete <module> <key|--all>
  ahw model list
  ahw model add <id> <name> <openai|anthropic|cli> <model-id> [--endpoint <url>] [--key-env <name>]
                [--price-in <usd>] [--price-out <usd>] [--context <tokens>] [--parallel <n>]
  ahw model remove <id>
  ahw assign <workflow> <block|--all> <model>
  ahw key set <model>     (the key is read from stdin, one line)
  ahw key delete <model>
  ahw key status <model>
  ahw purge <days> [--yes]
  ahw actions [user|assistant]     (the action log, newest first)
  ahw assistant ask <text> [--model <id>]   (one chat turn; tools that ask first are refused)
  ahw assistant cost               (tokens and USD of all assistant chats)
  ahw assistant chats [--all]      (newest first, 50 unless --all)
  ahw assistant draft <chat> --merge|--discard
  ahw plugin list
  ahw plugin install <folder|file.zip> [--replace] [--yes]   (lists the programs the plugin will run)
  ahw plugin remove <id> [--yes]           (without --yes it only says what is used)
  ahw plugin enable <id>
  ahw plugin disable <id>
(models live in $AHW_DATA_DIR, default <home>/AHWorkflow: models.json, plugins/ and workflows/)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Some(Ok(())) => ExitCode::SUCCESS,
        Some(Err(e)) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `None` means the arguments were not understood.
fn run(args: &[String]) -> Option<Result<(), String>> {
    Some(match args {
        [cmd, wf] if cmd == "validate" => Workflow::load(&PathBuf::from(wf))
            .and_then(|w| w.validate(&PortTypes::default()).map(|()| w))
            .map(|w| {
                for warning in w.warnings() {
                    eprintln!("warning: {warning}");
                }
                println!("ok: {wf}");
            })
            .map_err(|e| e.to_string()),
        [cmd, wf] if cmd == "step" => open_engine(Path::new(wf))
            .and_then(|e| e.step())
            .map(|n| println!("stepped {n} block(s)"))
            .map_err(|e| e.to_string()),
        [cmd, wf] if cmd == "run" => run_forever(Path::new(wf)),
        [cmd, wf, block] if cmd == "pause" => open_engine(Path::new(wf))
            .and_then(|e| e.pause(block))
            .map(|()| println!("paused: {block}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, block] if cmd == "resume" => open_engine(Path::new(wf))
            .and_then(|e| e.resume(block))
            .map(|()| println!("resumed: {block}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, don] if cmd == "pause-don" => open_engine(Path::new(wf))
            .and_then(|e| e.pause_don(don))
            .map(|()| println!("paused: {don}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, don] if cmd == "resume-don" => open_engine(Path::new(wf))
            .and_then(|e| e.resume_don(don))
            .map(|()| println!("resumed: {don}"))
            .map_err(|e| e.to_string()),
        // Prints the order's state file; a Claude Code run polls this between steps.
        [cmd, wf, don] if cmd == "don" => match ahw_core::engine::don_in(Path::new(wf), don) {
            Ok(Some(st)) => serde_json::to_string(&st)
                .map(|s| println!("{s}"))
                .map_err(|e| e.to_string()),
            Ok(None) => Err(format!("no job for order `{don}`")),
            Err(e) => Err(e.to_string()),
        },
        [cmd, wf] if cmd == "status" => {
            let wf = Path::new(wf);
            Workflow::load(wf).map_err(|e| e.to_string()).map(|_| {
                for p in ahw_core::engine::parked_in(wf) {
                    println!("waiting\t{}\t{}\t{}", p.block, p.job, p.reason);
                }
            })
        }
        [cmd, wf] if cmd == "pending" => open_engine(Path::new(wf))
            .and_then(|e| e.pending())
            .map(|list| {
                for p in list {
                    println!("{}\t{}\t{}", p.block, p.job, p.prompt);
                }
            })
            .map_err(|e| e.to_string()),
        [cmd, wf, block, job] if cmd == "approve" => open_engine(Path::new(wf))
            .and_then(|e| e.approve(block, job, Actor::User))
            .map(|()| println!("approved: {job}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, block, job, opts @ ..] if cmd == "reject" => {
            let reason = match opts {
                [] => None,
                [flag, text] if flag == "--reason" => Some(text.as_str()),
                _ => return None,
            };
            open_engine(Path::new(wf))
                .and_then(|e| e.reject(block, job, Actor::User, reason))
                .map(|()| println!("rejected: {job}"))
                .map_err(|e| e.to_string())
        }
        [cmd, wf] if cmd == "conversations" => conversations(Path::new(wf), &[]),
        [cmd, wf, rest @ ..] if cmd == "conversations" => conversations(Path::new(wf), rest),
        [cmd, wf, job] if cmd == "cancel" => open_engine(Path::new(wf))
            .and_then(|e| e.cancel(job))
            .map(|n| println!("cancelled: {job} ({n})"))
            .map_err(|e| e.to_string()),
        [cmd, wf, job] if cmd == "job" => ahw_core::report::render(Path::new(wf), job)
            .map(|text| print!("{text}"))
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("job `{job}` has no log in {wf}"),
                _ => e.to_string(),
            }),
        [cmd, wf, block, opts @ ..] if cmd == "trigger" => {
            let (mut text, mut file, mut don) = (None, None, None);
            let mut opts = opts.iter();
            while let Some(flag) = opts.next() {
                let slot = match flag.as_str() {
                    "--text" => &mut text,
                    "--file" => &mut file,
                    "--ma-don" => &mut don,
                    _ => return None,
                };
                *slot = Some(opts.next()?.as_str());
            }
            open_engine(Path::new(wf))
                .and_then(|e| match don {
                    Some(d) => e.trigger_don(block, text, file.map(Path::new), d),
                    None => e.trigger(block, text, file.map(Path::new)),
                })
                .map(|job| println!("{job}"))
                .map_err(|e| e.to_string())
        }
        [cmd, sub] if cmd == "model" && sub == "list" => list_models(&models())
            .map(|list| {
                for m in list {
                    let kind = serde_json::to_value(m.kind).unwrap_or_default();
                    println!(
                        "{}\t{}\t{}\t{}",
                        m.id,
                        m.name,
                        kind.as_str().unwrap_or(""),
                        m.model_id
                    );
                }
            })
            .map_err(|e| e.to_string()),
        [cmd, sub, id, name, kind, model_id, opts @ ..] if cmd == "model" && sub == "add" => {
            return model_add(id, name, kind, model_id, opts);
        }
        [cmd, sub, id] if cmd == "model" && sub == "remove" => model_remove(id),
        [cmd, sub, id] if cmd == "key" && matches!(sub.as_str(), "set" | "delete" | "status") => {
            key(sub, id)
        }
        [cmd, wf, block, model] if cmd == "assign" => assign(Path::new(wf), block, model),
        [cmd, days, rest @ ..]
            if cmd == "purge" && rest.iter().all(|a| a == "--yes") && rest.len() <= 1 =>
        {
            purge(days.parse().ok()?, !rest.is_empty())
        }
        [cmd, sub, text, opts @ ..] if cmd == "assistant" && sub == "ask" => {
            let model = match opts {
                [] => None,
                [flag, id] if flag == "--model" => Some(id.as_str()),
                _ => return None,
            };
            assistant_ask(text, model)
        }
        [cmd, sub] if cmd == "assistant" && sub == "cost" => {
            let sessions = ahw_core::assistant::session::Sessions::new(&data_dir());
            ahw_core::report::assistant_cost(&sessions)
                .map(|c| print!("{}", ahw_core::report::render_assistant_cost(&c)))
                .map_err(|e| e.to_string())
        }
        [cmd, sub, rest @ ..] if cmd == "assistant" && sub == "chats" => match rest {
            [] => list_chats(false),
            [all] if all == "--all" => list_chats(true),
            _ => return None,
        },
        [cmd, sub, id, how] if cmd == "assistant" && sub == "draft" => match how.as_str() {
            "--merge" => draft(id, true),
            "--discard" => draft(id, false),
            _ => return None,
        },
        [cmd] if cmd == "actions" => list_actions(None),
        [cmd, by] if cmd == "actions" && matches!(by.as_str(), "user" | "assistant") => {
            list_actions(Some(if by == "user" {
                Actor::User
            } else {
                Actor::Assistant
            }))
        }
        [cmd, sub, rest @ ..] if cmd == "plugin" => return plugin(sub, rest),
        _ => return None,
    })
}

/// `ahw plugin ...`: the same commands the Plugin page runs, as the user. `None`: not understood.
fn plugin(sub: &str, rest: &[String]) -> Option<Result<(), String>> {
    let data = data_dir();
    let ctx = Context::new();
    // The built-in kinds first, so a plugin that clashes with one is refused as in the app.
    let _builtins = registry::register_builtins(&ctx);
    let _approval = registry::register_approval(&ctx);
    let _run_workflow = registry::register_run_workflow(&ctx);
    let _ai = registry::register_ai(&ctx);
    let _end = registry::register_end_conversation(&ctx);
    let _secrets = ahw_core::secrets::provide(&ctx, ahw_core::secrets::default_store());
    let _log = actions::provide(&ctx, ActionLog::open(&data));
    let manager = PluginManager::new(ctx.clone(), &data);
    Some(match (sub, rest) {
        ("list", []) => {
            for r in manager.list() {
                let status = match &r.status {
                    PluginStatus::Enabled => "on".to_owned(),
                    PluginStatus::Disabled => "off".to_owned(),
                    PluginStatus::Error(why) => format!("error: {}", why.replace('\n', " ")),
                };
                println!(
                    "{}\t{}\t{}\t{status}\t{} blocks\t{} tools\t{} tabs",
                    r.id, r.title, r.version, r.blocks, r.tools, r.tabs
                );
            }
            Ok(())
        }
        ("install", rest) => {
            let (src, replace, yes) = parse_install_args(rest)?;
            let src_path = Path::new(src);
            if !replace {
                return Some(
                    install_plugin_as(&ctx, Actor::User, &manager, src_path)
                        .map(|id| {
                            println!("installed {id}");
                            print_plugin_commands(&manager, &id);
                        })
                        .map_err(|e| e.to_string()),
                );
            }
            let zip = src_path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
            let preview = if zip {
                manager.preview_replace_zip(src_path)
            } else {
                manager.preview_replace_dir(src_path)
            };
            let preview = match preview {
                Ok(p) => p,
                Err(e) => {
                    record_replace_error(&ctx, Actor::User, src_path, &e);
                    return Some(Err(e.to_string()));
                }
            };
            if preview.already_installed && preview.removed_usage.blocks > 0 && !yes {
                println!(
                    "replacing {} drops block(s) [{}] used by {} blocks in {} workflows: {}",
                    preview.info.id,
                    preview.removed_blocks.join(", "),
                    preview.removed_usage.blocks,
                    preview.removed_usage.workflows.len(),
                    preview.removed_usage.workflows.join(", "),
                );
                println!("nothing was replaced; add --yes to continue");
                return Some(Ok(()));
            }
            let remover = cli_remover();
            let keys = StoreKeys(ahw_core::secrets::store(&ctx));
            replace_plugin_as(&ctx, Actor::User, &manager, &*remover, &keys, src_path)
                .map(|rep| {
                    if rep.replaced {
                        let old_v = rep.old_version.as_deref().unwrap_or("error");
                        println!(
                            "replaced {}\t{} -> {}",
                            rep.info.id, old_v, rep.info.version
                        );
                    } else {
                        println!("installed {}", rep.info.id);
                    }
                    print_plugin_commands(&manager, &rep.info.id);
                    if !rep.removed_blocks.is_empty() {
                        println!("removed blocks\t{}", rep.removed_blocks.join(", "));
                    }
                    if !rep.removed_tools.is_empty() {
                        println!("removed tools\t{}", rep.removed_tools.join(", "));
                    }
                    if !rep.settings.reset_settings.is_empty() {
                        println!("reset settings\t{}", rep.settings.reset_settings.join(", "));
                    }
                    let deleted_secrets = deleted_secret_names(&rep);
                    if !deleted_secrets.is_empty() {
                        println!("removed secrets\t{}", deleted_secrets.join(", "));
                    }
                    for w in &rep.warnings {
                        println!("warning\t{w}");
                    }
                })
                .map_err(|e| e.to_string())
        }
        ("remove", [id, flag @ ..]) if flag.iter().all(|a| a == "--yes") && flag.len() <= 1 => {
            let usage = manager.usage(id);
            println!(
                "{} blocks in {} workflows use plugin {id}",
                usage.blocks,
                usage.workflows.len()
            );
            if flag.is_empty() {
                println!("nothing was removed; add --yes to move it to the Recycle Bin");
                return Some(Ok(()));
            }
            let keys = StoreKeys(ahw_core::secrets::store(&ctx));
            remove_plugin_as(
                &ctx,
                Actor::User,
                &manager,
                &ahw_core::retention::TrashRemover,
                &keys,
                id,
            )
            .map(|_| println!("removed {id}"))
            .map_err(|e| e.to_string())
        }
        ("enable" | "disable", [id]) => {
            set_plugin_enabled_as(&ctx, Actor::User, &manager, id, sub == "enable")
                .map(|()| println!("{sub}d {id}"))
                .map_err(|e| e.to_string())
        }
        _ => return None,
    })
}

fn parse_install_args(rest: &[String]) -> Option<(&str, bool, bool)> {
    let (mut src, mut replace, mut yes) = (None, false, false);
    for a in rest {
        match a.as_str() {
            "--replace" if !replace => replace = true,
            "--yes" if !yes => yes = true,
            s if s.starts_with('-') => return None,
            s if src.is_none() => src = Some(s),
            _ => return None,
        }
    }
    let src = src?;
    if yes && !replace {
        return None;
    }
    Some((src, replace, yes))
}

fn print_plugin_commands(manager: &PluginManager, id: &str) {
    for c in manager.info(id).map(|i| i.commands).unwrap_or_default() {
        // The listener is not run once per job like the rest (G7 item 33).
        let note = if c.of == "listen" {
            "\t(kept running while a workflow that uses the plugin runs)"
        } else {
            ""
        };
        println!("runs\t{}\t{}\t{}{note}", c.of, c.name, c.line);
    }
}

fn cli_remover() -> Box<dyn ahw_core::retention::Remover> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("AHW_TRASH_DIR").filter(|v| !v.is_empty()) {
        struct DirRemover(PathBuf);
        impl ahw_core::retention::Remover for DirRemover {
            fn remove(&self, path: &Path) -> std::io::Result<()> {
                std::fs::create_dir_all(&self.0)?;
                let name = path.file_name().unwrap_or_default();
                let dest = self.0.join(name);
                if dest.is_dir() {
                    std::fs::remove_dir_all(&dest)?;
                }
                std::fs::rename(path, &dest)
            }
        }
        return Box::new(DirRemover(PathBuf::from(dir)));
    }
    Box::new(ahw_core::retention::TrashRemover)
}

/// The tools of a chat without a window: no workflow tab to open, an `Editor` per workflow.
struct CliHost {
    ctx: Context,
    root: PathBuf,
}

impl ahw_core::assistant::tools::Host for CliHost {
    fn engine(&self, workflow: &str) -> Result<Arc<ahw_core::host::Host>, String> {
        // shortcut: a new host per call, so a workflow started here ends with this process.
        Ok(Arc::new(ahw_core::host::Host::new(
            &self.root.join(workflow),
            self.ctx.clone(),
        )))
    }
    fn open_workflow(&self, _: &str) -> Result<(), String> {
        Err("không có cửa sổ để mở workflow".to_owned())
    }
}

/// `ahw assistant ask`: one turn, the answer on stdout. Nobody is there to confirm, so a tool
/// that asks first is refused and each refusal is named on stderr.
fn assistant_ask(text: &str, model: Option<&str>) -> Result<(), String> {
    use ahw_core::assistant::agent::Agent;
    use ahw_core::assistant::session::{SessionEvent, Sessions};
    use ahw_core::assistant::tools::Tools;
    use ahw_core::assistant::{AssistantSettings, Redactor};

    let data = data_dir();
    let settings = AssistantSettings::load(&data).map_err(|e| e.to_string())?;
    let id = model
        .map(str::to_owned)
        .or_else(|| settings.model.clone())
        .filter(|m| !m.is_empty())
        .ok_or("chưa chọn model: dùng --model <id> hoặc chọn ở trang Trợ lý AI")?;
    let def = list_models(&models())
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("không có model `{id}`"))?;
    let ctx = Context::new();
    let _regs = [
        models::provide(&ctx, &data.join("models.json")),
        ahw_core::secrets::provide(&ctx, ahw_core::secrets::default_store()),
        actions::provide(&ctx, ActionLog::open(&data)),
        skill::provide(&ctx, &data.join("skills")),
    ];
    let provider =
        ahw_core::ai::provider_for(Some(&ctx), &def, &data).map_err(|e| e.to_string())?;
    let store = ahw_core::secrets::store(&ctx);
    let redactor = Arc::new(Redactor::collect(
        &list_models(&models()).map_err(|e| e.to_string())?,
        |n| std::env::var(n).ok(),
        store.as_deref(),
        &[],
    ));
    let host = Arc::new(CliHost {
        ctx: ctx.clone(),
        root: data.join("workflows"),
    });
    let tools = Arc::new(Tools::new(ctx.clone(), &data, host));
    let sessions = Sessions::new(&data).with_redactor(Arc::clone(&redactor));
    let log = sessions.create().map_err(|e| e.to_string())?;
    let chat = log.id().to_owned();
    let agent = Agent::new(ctx, &data, tools, def, provider, settings, log).with_redactor(redactor);
    let done = agent.run_turn(text, None, &AtomicBool::new(false));
    let events = sessions
        .open(&chat)
        .and_then(|l| l.events())
        .unwrap_or_default();
    for line in events {
        if let SessionEvent::Confirm {
            summary: Some(s), ..
        } = line.event
        {
            eprintln!("đã từ chối tự động (không có người xác nhận): {s}");
        }
    }
    println!("{}", done.map_err(|e| e.to_string())?.text);
    Ok(())
}

/// The chats the app's list shows; a longer list is for `--all`.
const CHATS_SHOWN: usize = 50;

/// The name the user gave a chat in the app (`assistant/chat-names.json`), if any.
fn chat_name(data: &Path, id: &str) -> Option<String> {
    let text = std::fs::read_to_string(data.join("assistant").join("chat-names.json")).ok()?;
    let names: std::collections::BTreeMap<String, String> = serde_json::from_str(&text).ok()?;
    names.get(id).cloned()
}

/// A chat's drafts from its folder, merged or thrown away through `ctx`.
fn chat_flow(
    ctx: Context,
    dir: &Path,
    id: &str,
    name: &str,
) -> Result<ahw_core::assistant::hub::ChatFlow, String> {
    let hub = ahw_core::assistant::hub::FlowHub::new(ctx, PortTypes::default());
    ahw_core::assistant::hub::ChatFlow::open(hub, dir, id, name).map_err(|e| e.to_string())
}

/// `ahw assistant chats`: `id  name  state  N thay đổi  time`, newest first. Reads only.
fn list_chats(all: bool) -> Result<(), String> {
    use ahw_core::assistant::Redactor;
    use ahw_core::assistant::session::{SessionEvent, Sessions};

    let data = data_dir();
    let chats = Sessions::new(&data).list().map_err(|e| e.to_string())?;
    if chats.is_empty() {
        println!("chưa có cuộc chat nào");
        return Ok(());
    }
    let store = ahw_core::secrets::default_store();
    let known = list_models(&models()).unwrap_or_default();
    let redactor = Redactor::collect(&known, |n| std::env::var(n).ok(), Some(&*store), &[]);
    let sessions = Sessions::new(&data);
    let shown = if all { chats.len() } else { CHATS_SHOWN };
    for c in chats.iter().take(shown) {
        let log = sessions.open(&c.id).map_err(|e| e.to_string())?;
        let events = log.events().map_err(|e| e.to_string())?;
        let cut = ahw_core::assistant::pool::mid_turn(&events);
        // Mask before the 60-character cut, as the app's `name_of`: a key across the cut leaves no prefix.
        let first = events.into_iter().find_map(|l| match l.event {
            SessionEvent::User { text } => Some(redactor.redact(&text).chars().take(60).collect()),
            _ => None,
        });
        let name = chat_name(&data, &c.id)
            .or_else(|| first.filter(|t: &String| !t.is_empty()))
            .unwrap_or_else(|| c.id.clone());
        // A read-only list: one damaged draft is reported and the rest still print.
        let drafts = match chat_flow(Context::new(), log.dir(), &c.id, &name) {
            Ok(flow) => flow.pending(),
            Err(e) => {
                eprintln!("{}: {e}", c.id);
                continue;
            }
        };
        let changes: usize = drafts.iter().map(|d| d.1).sum();
        let state = match (cut, drafts.is_empty()) {
            (true, _) => "dở lượt",
            (false, false) => "có nháp",
            (false, true) => "nghỉ",
        };
        let ms = i64::try_from(c.time_ms).unwrap_or_default();
        let time = chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default();
        let name = redactor.redact(&name).replace(['\t', '\n', '\r'], " ");
        println!(
            "{}\t{name}\t{state}\t{changes} thay đổi\t{}",
            c.id,
            time.format("%Y-%m-%d %H:%M")
        );
    }
    if chats.len() > shown {
        println!(
            "còn {} cuộc cũ hơn; xem hết: ahw assistant chats --all",
            chats.len() - shown
        );
    }
    Ok(())
}

/// `ahw assistant draft <id> --merge|--discard`: every draft of the chat, as the app's buttons.
fn draft(id: &str, merge: bool) -> Result<(), String> {
    use ahw_core::assistant::hub::FlowAccess;

    let data = data_dir();
    let log = ahw_core::assistant::session::Sessions::new(&data)
        .open(id)
        .map_err(|_| format!("không có cuộc chat `{id}` (xem `ahw assistant chats`)"))?;
    let name = chat_name(&data, id).unwrap_or_else(|| id.to_owned());
    let (ctx, _log) = audited();
    let flow = chat_flow(ctx, log.dir(), id, &name)?;
    let drafts = flow.pending();
    if drafts.is_empty() {
        return Err(format!("cuộc `{id}` không có nháp nào"));
    }
    let mut blocked = 0;
    for (dir, n, _) in drafts {
        let wf = dir.file_name().unwrap_or_default().to_string_lossy();
        if !merge {
            flow.discard(&dir);
            println!("đã bỏ nháp {n} thay đổi của `{wf}`");
            continue;
        }
        match flow.merge_now(&dir) {
            Ok(m) => println!(
                "đã gộp {} thay đổi vào `{wf}`",
                m.map_or(0, |m| m.n_changes)
            ),
            Err(b) => {
                eprintln!("chưa gộp `{wf}`: {}", b.reason);
                blocked += 1;
            }
        }
    }
    match blocked {
        0 => Ok(()),
        n => Err(format!("{n} nháp chưa gộp được; nháp vẫn còn")),
    }
}

/// A context whose commands write to the action log of the data folder, as the user.
fn audited() -> (Context, Registration) {
    let ctx = Context::new();
    let reg = actions::provide(&ctx, ActionLog::open(&data_dir()));
    (ctx, reg)
}

/// `ahw actions`: one line per action, `time (UTC)  by  command  target  ok|failed  summary`.
fn list_actions(by: Option<Actor>) -> Result<(), String> {
    let filter = Filter {
        by,
        ..Filter::default()
    };
    for a in ActionLog::open(&data_dir()).read(&filter) {
        let ms = i64::try_from(a.time_ms).unwrap_or_default();
        let time = chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default();
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            time.format("%Y-%m-%d %H:%M:%S"),
            a.by.as_str(),
            a.command,
            a.target,
            if a.ok { "ok" } else { "failed" },
            a.summary
        );
    }
    Ok(())
}

/// Lists the finished jobs older than `days`; with `yes`, moves them to the Recycle Bin.
fn purge(days: u32, yes: bool) -> Result<(), String> {
    use ahw_core::retention::{TrashRemover, plan};
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let dir = data_dir();
    let p = plan(&dir, now, days).map_err(|e| e.to_string())?;
    for i in &p.jobs {
        println!(
            "{}/{}\t{} bytes\t{} files",
            i.workflow, i.job, i.bytes, i.files
        );
    }
    println!(
        "{} jobs, {} bytes older than {days} days",
        p.jobs.len(),
        p.total_bytes
    );
    if !yes {
        println!("nothing was removed; add --yes to move them to the Recycle Bin");
        return Ok(());
    }
    let (ctx, _log) = audited();
    let done = purge_as(&ctx, Actor::User, &dir, &p, &TrashRemover);
    println!(
        "moved: {}, skipped: {}, failed: {}",
        done.removed.len(),
        done.skipped.len(),
        done.failed.len()
    );
    for (i, e) in &done.failed {
        eprintln!("failed: {}/{}: {e}", i.workflow, i.job);
    }
    if done.failed.is_empty() {
        Ok(())
    } else {
        Err("some jobs could not be moved".into())
    }
}

/// The engine of `wf` with every block type the app has: the built-in ones, `approval`, `ai`
/// (with its models, skills and parallel limits from `$AHW_DATA_DIR`) and the plugins there.
fn open_engine(wf: &Path) -> Result<Engine, EngineError> {
    let data = data_dir();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx)?;
    regs.push(registry::register_approval(&ctx)?);
    regs.push(registry::register_run_workflow(&ctx)?);
    regs.push(registry::register_ai(&ctx)?);
    regs.push(registry::register_end_conversation(&ctx)?);
    regs.push(ahw_core::ai::provide_ping(&ctx));
    regs.push(limits::provide(&ctx));
    regs.push(ahw_core::plugin_limits::provide(&ctx));
    regs.push(skill::provide(&ctx, &data.join("skills")));
    regs.push(models::provide(&ctx, &data.join("models.json")));
    regs.push(ahw_core::secrets::provide(
        &ctx,
        ahw_core::secrets::default_store(),
    ));
    let plugins = data.join("plugins");
    if plugins.is_dir() {
        let loaded = plugin::load_dir(&ctx, &plugins);
        regs.extend(loaded.map_err(|e| std::io::Error::other(e.to_string()))?);
    }
    Ok(Engine::new(wf, ctx)?.keeping(regs))
}

/// `$AHW_DATA_DIR`, else `<home>/AHWorkflow` like the app.
fn data_dir() -> PathBuf {
    std::env::var_os("AHW_DATA_DIR").map_or_else(
        || {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map_or_else(PathBuf::new, PathBuf::from)
                .join("AHWorkflow")
        },
        PathBuf::from,
    )
}

fn models() -> Models {
    Models::open(data_dir().join("models.json"))
}

/// `None` for a usage mistake (unknown kind or flag, missing value).
fn model_add(
    id: &str,
    name: &str,
    kind: &str,
    model_id: &str,
    opts: &[String],
) -> Option<Result<(), String>> {
    let kind: ModelKind = serde_json::from_value(kind.into()).ok()?;
    let mut def = ModelDef {
        id: id.to_owned(),
        name: name.to_owned(),
        kind,
        model_id: model_id.to_owned(),
        endpoint: String::new(),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel: 4,
    };
    let mut opts = opts.iter();
    while let Some(flag) = opts.next() {
        let value = opts.next()?;
        match flag.as_str() {
            "--endpoint" => def.endpoint = value.clone(),
            "--key-env" => def.key_env = value.clone(),
            "--price-in" => def.price_in = value.parse().ok()?,
            "--price-out" => def.price_out = value.parse().ok()?,
            "--context" => def.context_tokens = value.parse().ok()?,
            "--parallel" => def.max_parallel = value.parse().ok()?,
            _ => return None,
        }
    }
    Some(
        add_model_as(&audited().0, Actor::User, &models(), def)
            .map(|_| println!("added: {id}"))
            .map_err(|e| e.to_string()),
    )
}

/// Removes the model and lists the blocks that now have none, one `workflow/block` per line.
fn model_remove(id: &str) -> Result<(), String> {
    let root = data_dir().join("workflows");
    let dirs: Vec<PathBuf> = ahw_core::catalog::list(&root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|e| e.dir)
        .collect();
    let refs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    let store = ahw_core::secrets::default_store();
    let (ctx, _log) = audited();
    let removed = remove_model_and_key_as(&ctx, Actor::User, &models(), store.as_ref(), id, &refs)
        .map_err(|e| e.to_string())?;
    println!("removed: {id}");
    if let Some(e) = removed.key_error {
        eprintln!("warning: the saved key was not deleted: {e}");
    }
    for a in removed.affected {
        println!("no model: {}/{}", a.workflow, a.block);
    }
    Ok(())
}

/// `ahw key set|delete|status <model>`. A key is never printed, and `set` reads it from stdin so
/// it stays out of the command line and the shell history.
fn key(sub: &str, id: &str) -> Result<(), String> {
    let def = list_models(&models())
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("unknown model `{id}` (see `ahw model list`)"))?;
    let store = ahw_core::secrets::default_store();
    match sub {
        "set" => {
            let mut line = String::new();
            std::io::stdin()
                .read_line(&mut line)
                .map_err(|e| e.to_string())?;
            set_key_as(&audited().0, Actor::User, store.as_ref(), id, &line)
                .map_err(|e| e.to_string())?;
            println!("saved: {id}");
        }
        "delete" => {
            let had = delete_key_as(&audited().0, Actor::User, store.as_ref(), id)
                .map_err(|e| e.to_string())?;
            println!("{}: {id}", if had { "deleted" } else { "no saved key" });
        }
        _ => {
            let s = key_status(&def, |n| std::env::var(n).ok(), store.as_ref())
                .map_err(|e| e.to_string())?;
            match s.source {
                KeySource::Env(var) => println!("env {var}"),
                KeySource::Stored => println!("stored"),
                KeySource::Missing => println!("missing"),
            }
        }
    }
    Ok(())
}

/// `ahw conversations <workflow> [list | delete <module> <key|--all>]` (G12 item 48).
fn conversations(wf: &Path, args: &[String]) -> Result<(), String> {
    let now = ahw_core::ai::keep::SystemClock.now_ms();
    match args {
        [] => list_conversations(wf, now),
        [sub] if sub == "list" => list_conversations(wf, now),
        [sub, module, which] if sub == "delete" => {
            let key = (which != "--all").then_some(which.as_str());
            let found = ahw_core::command::list_conversations(wf, now)
                .iter()
                .filter(|i| i.module == *module && key.is_none_or(|k| i.key == k))
                .count();
            if found == 0 {
                return Err(format!(
                    "không có hội thoại nào của module `{module}` khớp `{which}`"
                ));
            }
            let n = ahw_core::command::delete_conversation(wf, module, key, now)
                .map_err(|e| e.to_string())?;
            println!("đã xóa {n} hội thoại của module {module}");
            Ok(())
        }
        _ => Err(
            "dùng: ahw conversations <workflow> [list | delete <module> <khóa|--all>]".to_owned(),
        ),
    }
}

fn list_conversations(wf: &Path, now: u64) -> Result<(), String> {
    for i in ahw_core::command::list_conversations(wf, now) {
        let warm = if i.warm {
            "đang giữ ấm".to_owned()
        } else {
            format!("không giữ ấm {}", i.reason)
        };
        println!(
            "{}\t{}\t{} lượt\tcòn {} phút\t{}\t{} ping\t{:.4} USD",
            i.module,
            i.key,
            i.turns,
            i.left_ms / 60_000,
            warm.trim_end(),
            i.pings,
            i.spent_usd
        );
    }
    Ok(())
}

/// `block` is a block id, or `--all` for every `ai` block; the model must be listed.
fn assign(wf: &Path, block: &str, model: &str) -> Result<(), String> {
    let known = list_models(&models()).map_err(|e| e.to_string())?;
    if !known.iter().any(|m| m.id == model) {
        return Err(format!("unknown model `{model}` (see `ahw model list`)"));
    }
    let (ctx, _log) = audited();
    let mut editor = Editor::open(wf, ctx, PortTypes::default()).map_err(|e| e.to_string())?;
    if block == "--all" {
        let n = editor.assign_all(model).map_err(|e| e.to_string())?;
        println!("assigned: {model} to {n} block(s)");
    } else {
        editor
            .assign_model(block, model)
            .map_err(|e| e.to_string())?;
        println!("assigned: {model} to {block}");
    }
    Ok(())
}

/// Runs the engine until the process is killed; the next start recovers.
fn run_forever(wf: &Path) -> Result<(), String> {
    let engine = open_engine(wf).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(Arc::new(engine).run(Arc::new(AtomicBool::new(false))))
        .map_err(|e| e.to_string())
}

fn deleted_secret_names(rep: &ReplaceReport) -> Vec<&str> {
    rep.settings
        .removed_secrets
        .iter()
        .map(String::as_str)
        .filter(|k| !rep.failed_secrets.iter().any(|f| f == k))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::deleted_secret_names;
    use ahw_core::plugin::PluginInfo;
    use ahw_core::plugin_settings::SettingsChanges;
    use ahw_core::plugins::{ReplaceReport, Usage};

    #[test]
    fn removed_secrets_line_excludes_keys_with_delete_warnings() {
        let rep = ReplaceReport {
            info: PluginInfo {
                id: "p".into(),
                title: "P".into(),
                version: "2.0.0".into(),
                description: String::new(),
                blocks: Vec::new(),
                tools: Vec::new(),
                settings: Vec::new(),
                setting_groups: Vec::new(),
                tabs: Vec::new(),
                file_menus: Vec::new(),
                lessons: Vec::new(),
                commands: Vec::new(),
                listen: None,
            },
            replaced: true,
            old_version: Some("1.0.0".into()),
            removed_blocks: Vec::new(),
            removed_tools: Vec::new(),
            removed_usage: Usage::default(),
            settings: SettingsChanges {
                reset_settings: Vec::new(),
                removed_secrets: vec!["k".into(), "k_ok".into()],
            },
            warnings: vec!["could not delete removed secret `k`: keyring locked".into()],
            failed_secrets: vec!["k".into()],
        };
        assert_eq!(deleted_secret_names(&rep), vec!["k_ok"]);
    }
}
