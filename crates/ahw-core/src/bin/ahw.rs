//! `ahw` command line. G1 subcommands grow here; `validate` is the first.

use std::path::PathBuf;
use std::process::ExitCode;

use ahw_core::model::Workflow;
use ahw_core::types::PortTypes;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, wf] if cmd == "validate" => {
            let r =
                Workflow::load(&PathBuf::from(wf)).and_then(|w| w.validate(&PortTypes::default()));
            match r {
                Ok(()) => {
                    println!("ok: {wf}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            eprintln!("usage: ahw validate <workflow>");
            ExitCode::from(2)
        }
    }
}
