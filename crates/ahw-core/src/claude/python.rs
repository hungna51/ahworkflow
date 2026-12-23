//! A Python that really runs, for the order sessions (G19). A name on `PATH` is not enough:
//! the shortcut of the Windows Store only prints that Python was not found.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use crate::plugin::{bind_to_job, hidden, kill_tree};

/// How long one candidate may take.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);
/// Tried in this order.
const NAMES: [&str; 3] = ["python", "py", "python3"];

fn exe_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The path without links, also for a file that cannot be opened (a Store alias).
fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| {
        let linked = (path.parent().zip(path.file_name()))
            .and_then(|(dir, name)| Some(dir.canonicalize().ok()?.join(name)));
        linked.unwrap_or_else(|| path.to_owned())
    })
}

/// Its components, comparable: one spelling, and one case where Windows ignores it.
fn spelled(path: &Path) -> Vec<String> {
    let text = path.to_string_lossy();
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    let text = if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_owned()
    };
    text.split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != ".")
        .map(str::to_owned)
        .collect()
}

/// Whether `path`, as written or where it leads, stands in one of `forbidden`.
fn within(path: &Path, forbidden: &[PathBuf]) -> bool {
    let at = [spelled(path), spelled(&resolved(path))];
    // An empty entry would stand for every path.
    let mut named = forbidden.iter().filter(|r| !spelled(r).is_empty());
    named.any(|root| {
        let roots = [spelled(root), spelled(&resolved(root))];
        (at.iter()).any(|a| roots.iter().any(|r| a.starts_with(r)))
    })
}

/// Something that is not a folder. A Store alias cannot be followed, so the link is not.
fn present(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| !m.is_dir())
}

/// The first interpreter of `path` (the value of `PATH`) that `probe` says runs. Only absolute
/// local folders of `path` are looked at, never the current folder, and nothing that stands in
/// `forbidden` (the folders a session can write) is run or taken.
pub fn find(
    path: &OsStr,
    forbidden: &[PathBuf],
    probe: &dyn Fn(&Path) -> Option<PathBuf>,
) -> Option<PathBuf> {
    let dirs: Vec<PathBuf> = std::env::split_paths(path)
        .filter(|d| d.is_absolute() && !d.to_string_lossy().starts_with(r"\\"))
        .collect();
    for name in NAMES {
        for dir in &dirs {
            let candidate = dir.join(exe_name(name));
            if !present(&candidate) || within(&candidate, forbidden) {
                continue;
            }
            let Some(said) = probe(&candidate) else {
                continue;
            };
            // The session is told to run `python`: that name must stand beside it.
            let python = said.with_file_name(exe_name("python"));
            if python.is_absolute() && present(&python) && !within(&python, forbidden) {
                return Some(python);
            }
        }
    }
    None
}

/// Runs `exe` and takes the interpreter it says it is; `None` when it does not run in time.
pub fn probe(exe: &Path, timeout: Duration) -> Option<PathBuf> {
    let mut child = hidden(exe)
        // `-I`: nothing of the current folder or of the environment is loaded.
        .args(["-I", "-X", "utf8", "-c", "import sys;print(sys.executable)"])
        .current_dir(exe.parent()?)
        .env_remove("VIRTUAL_ENV")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    bind_to_job(&child);
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut text = String::new();
        if stdout.read_to_string(&mut text).is_ok() {
            let _ = tx.send(text);
        }
    });
    let until = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => thread::sleep(Duration::from_millis(20)),
            _ => {
                kill_tree(&mut child);
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    let text = rx.recv_timeout(Duration::from_secs(1)).ok()?;
    let said = PathBuf::from(text.lines().last()?.trim());
    (said.is_absolute() && present(&said)).then_some(said)
}

type Answer = Arc<OnceLock<Option<PathBuf>>>;

/// [`find`] on the `PATH` of this process, once for each list of folders while the app runs.
/// It may take seconds the first time: not for the interface thread.
pub fn cached(forbidden: &[PathBuf]) -> Option<PathBuf> {
    static KEPT: Mutex<Vec<(Vec<PathBuf>, Answer)>> = Mutex::new(Vec::new());
    let answer = {
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        // A Python that was removed is looked for again.
        kept.retain(|(_, a)| !matches!(a.get(), Some(Some(p)) if !present(p)));
        match kept.iter().find(|(f, _)| f == forbidden) {
            Some((_, a)) => Arc::clone(a),
            None => {
                let a = Answer::default();
                kept.push((forbidden.to_vec(), Arc::clone(&a)));
                a
            }
        }
    };
    let look = || {
        let path = std::env::var_os("PATH")?;
        find(&path, forbidden, &|exe| probe(exe, PROBE_TIMEOUT))
    };
    answer.get_or_init(look).clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_program_that_does_not_end_in_time_is_given_up() {
        // A batch file takes the arguments and waits.
        let dir = tempfile::tempdir().unwrap();
        let slow = dir.path().join("slow.cmd");
        std::fs::write(&slow, "@ping -n 30 127.0.0.1 >nul\r\n").unwrap();
        let started = Instant::now();
        assert_eq!(probe(&slow, Duration::from_millis(500)), None);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[cfg(windows)]
    #[test]
    fn the_interpreter_a_program_names_is_taken() {
        let dir = tempfile::tempdir().unwrap();
        let python = dir.path().join("python.exe");
        std::fs::write(&python, "").unwrap();
        let fake = dir.path().join("fake.cmd");
        std::fs::write(&fake, format!("@echo {}\r\n", python.display())).unwrap();
        assert_eq!(probe(&fake, PROBE_TIMEOUT), Some(python));
    }
}
