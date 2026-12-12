//! `ahw` command line. G1 subcommands grow here.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use ahw_core::engine::{Actor, Engine};
use ahw_core::model::Workflow;
use ahw_core::types::PortTypes;

const USAGE: &str = "usage:
  ahw validate <workflow>
  ahw trigger <workflow> <block> [--text <text>] [--file <path>]
  ahw step <workflow>
  ahw run <workflow>
  ahw pause <workflow> <block>
  ahw resume <workflow> <block>
  ahw job <workflow> <job>
  ahw pending <workflow>
  ahw approve <workflow> <block> <job>
  ahw reject <workflow> <block> <job> [--reason <text>]
  ahw cancel <workflow> <job>";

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
        [cmd, wf] if cmd == "step" => Engine::open(Path::new(wf))
            .and_then(|e| e.step())
            .map(|n| println!("stepped {n} block(s)"))
            .map_err(|e| e.to_string()),
        [cmd, wf] if cmd == "run" => run_forever(Path::new(wf)),
        [cmd, wf, block] if cmd == "pause" => Engine::open(Path::new(wf))
            .and_then(|e| e.pause(block))
            .map(|()| println!("paused: {block}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, block] if cmd == "resume" => Engine::open(Path::new(wf))
            .and_then(|e| e.resume(block))
            .map(|()| println!("resumed: {block}"))
            .map_err(|e| e.to_string()),
        [cmd, wf] if cmd == "pending" => Engine::open(Path::new(wf))
            .and_then(|e| e.pending())
            .map(|list| {
                for p in list {
                    println!("{}\t{}\t{}", p.block, p.job, p.prompt);
                }
            })
            .map_err(|e| e.to_string()),
        [cmd, wf, block, job] if cmd == "approve" => Engine::open(Path::new(wf))
            .and_then(|e| e.approve(block, job, Actor::User))
            .map(|()| println!("approved: {job}"))
            .map_err(|e| e.to_string()),
        [cmd, wf, block, job, opts @ ..] if cmd == "reject" => {
            let reason = match opts {
                [] => None,
                [flag, text] if flag == "--reason" => Some(text.as_str()),
                _ => return None,
            };
            Engine::open(Path::new(wf))
                .and_then(|e| e.reject(block, job, Actor::User, reason))
                .map(|()| println!("rejected: {job}"))
                .map_err(|e| e.to_string())
        }
        [cmd, wf, job] if cmd == "cancel" => Engine::open(Path::new(wf))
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
            let (mut text, mut file) = (None, None);
            let mut opts = opts.iter();
            while let Some(flag) = opts.next() {
                let slot = match flag.as_str() {
                    "--text" => &mut text,
                    "--file" => &mut file,
                    _ => return None,
                };
                *slot = Some(opts.next()?.as_str());
            }
            Engine::open(Path::new(wf))
                .and_then(|e| e.trigger(block, text, file.map(Path::new)))
                .map(|job| println!("{job}"))
                .map_err(|e| e.to_string())
        }
        _ => return None,
    })
}

/// Runs the engine until the process is killed; the next start recovers.
fn run_forever(wf: &Path) -> Result<(), String> {
    let engine = Engine::open(wf).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(Arc::new(engine).run(Arc::new(AtomicBool::new(false))))
        .map_err(|e| e.to_string())
}
