//! The real [`Cli`]: the Claude Code the user installed, run with `std::process`.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::{Cli, Pipe};
use crate::plugin::{bind_to_job, hidden, kill_tree, run_child};

/// How long a process may take to end once its input is closed, before it is killed.
const EXIT_GRACE: Duration = Duration::from_secs(3);
const UPDATE_TIMEOUT: Duration = Duration::from_secs(600);
const UPDATE_RETRY: Duration = Duration::from_millis(200);
/// Lines of the error output kept to explain a failure.
const STDERR_LINES: usize = 5;

/// Claude Code at `program` (see [`find`]).
pub struct SystemCli {
    program: PathBuf,
}

impl SystemCli {
    pub fn new(program: PathBuf) -> Self {
        Self { program }
    }
}

/// The installed Claude Code: `claude.exe` on `PATH` or in `%USERPROFILE%\.local\bin`, and
/// only then the `claude.cmd` of an npm install.
pub fn find() -> Option<PathBuf> {
    let path: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    let on_path = |name: &str| path.iter().map(|d| d.join(name)).find(|p| p.is_file());
    if !cfg!(windows) {
        return on_path("claude");
    }
    on_path("claude.exe")
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|h| Path::new(&h).join(r".local\bin\claude.exe"))
                .filter(|p| p.is_file())
        })
        .or_else(|| on_path("claude.cmd"))
}

/// What `claude --version` says.
pub fn version(program: &Path) -> Result<String, String> {
    let out = hidden(program)
        .arg("--version")
        .env_remove("CLAUDECODE")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("không chạy được {}: {e}", program.display()))?;
    if !out.status.success() {
        return Err(format!("`claude --version` lỗi ({})", out.status));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Processes of [`SystemCli`] that are alive.
static RUNNING: AtomicUsize = AtomicUsize::new(0);
/// `claude update` runs.
static UPDATING: AtomicBool = AtomicBool::new(false);

/// How many Claude Code processes the app has open.
pub fn running() -> usize {
    RUNNING.load(Ordering::SeqCst)
}

/// Runs `claude update` to its end.
pub fn update(program: &Path) -> Result<(), String> {
    let none: [(&str, &str); 0] = [];
    UPDATING.store(true, Ordering::SeqCst);
    let ran = run_child(
        &program.to_string_lossy(),
        &["update".to_owned()],
        none,
        &std::env::temp_dir(),
        String::new(),
        UPDATE_TIMEOUT,
    );
    UPDATING.store(false, Ordering::SeqCst);
    let (status, stdout, stderr) = ran?;
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!(
            "`claude update` lỗi ({s}). {} {}",
            stdout.trim(),
            stderr.trim()
        )),
        Err(e) => Err(format!("`claude update`: {e}")),
    }
}

/// A temp file removed on drop.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// `cmd.exe` mangles quotes in arguments, so for a batch file the inline JSON of `flag` is
/// passed as a file.
fn config_file(args: &mut [String], flag: &str) -> Result<Option<TempFile>, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let Some(at) = args.iter().position(|a| a == flag) else {
        return Ok(None);
    };
    let Some(value) = args.get_mut(at + 1) else {
        return Ok(None);
    };
    let path = std::env::temp_dir().join(format!(
        "ahw-mcp-{}-{}.json",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(&path, value.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
    *value = path.to_string_lossy().into_owned();
    Ok(Some(TempFile(path)))
}

struct Process {
    child: Child,
    /// `None` once dropped: the writer thread ends and the input closes.
    input: Option<Sender<String>>,
    lines: Receiver<String>,
    errors: Arc<Mutex<VecDeque<String>>>,
    _config: [Option<TempFile>; 2],
    #[cfg(windows)]
    _job: Option<win32job::Job>,
}

/// Calls `each` with every line of `pipe` until it closes or `each` says stop.
fn pump(pipe: impl Read, mut each: impl FnMut(String) -> bool) {
    let mut reader = BufReader::new(pipe);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(n) if n > 0 => {}
            _ => return,
        }
        if !each(String::from_utf8_lossy(&buf).trim_end().to_owned()) {
            return;
        }
    }
}

impl Cli for SystemCli {
    fn open(&self, args: &[String], cwd: &Path) -> Result<Box<dyn Pipe>, String> {
        self.open_with_env(args, cwd, &[])
    }

    fn open_with_env(
        &self,
        args: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> Result<Box<dyn Pipe>, String> {
        let mut args = args.to_vec();
        let batch = self
            .program
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        let mut config = [None, None];
        if batch {
            config = [
                config_file(&mut args, "--mcp-config")?,
                config_file(&mut args, "--settings")?,
            ];
        }
        let mut command = hidden(&self.program);
        command
            .args(&args)
            .current_dir(cwd)
            .env_remove("CLAUDECODE")
            .envs(env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = loop {
            match command.spawn() {
                Ok(child) => break child,
                // The program is away for a moment while an update puts the new one there.
                Err(_) if UPDATING.load(Ordering::SeqCst) => thread::sleep(UPDATE_RETRY),
                Err(e) => return Err(format!("không chạy được Claude Code: {e}")),
            }
        };
        RUNNING.fetch_add(1, Ordering::SeqCst);
        bind_to_job(&child);
        #[cfg(windows)]
        let job = crate::listen::own_job(&child);
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let (input, outbox) = mpsc::channel::<String>();
        // Written on a thread so a process that does not read cannot block the turn.
        thread::spawn(move || {
            for mut line in outbox {
                line.push('\n');
                if stdin
                    .write_all(line.as_bytes())
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let stdout = child.stdout.take().expect("stdout is piped");
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || pump(stdout, |line| tx.send(line).is_ok()));
        let errors = Arc::new(Mutex::new(VecDeque::new()));
        let stderr = child.stderr.take().expect("stderr is piped");
        let kept = Arc::clone(&errors);
        thread::spawn(move || {
            pump(stderr, |line| {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                if kept.len() == STDERR_LINES {
                    kept.pop_front();
                }
                kept.push_back(line.chars().take(500).collect::<String>());
                true
            });
        });
        Ok(Box::new(Process {
            child,
            input: Some(input),
            lines,
            errors,
            _config: config,
            #[cfg(windows)]
            _job: job,
        }))
    }
}

impl Process {
    fn closed(&self) -> String {
        let errors = self.errors.lock().unwrap_or_else(PoisonError::into_inner);
        let errors: Vec<&str> = errors.iter().map(String::as_str).collect();
        format!("Claude Code đã thoát. {}", errors.join(" "))
    }
}

impl Pipe for Process {
    fn send(&mut self, line: &str) -> Result<(), String> {
        let sent = self
            .input
            .as_ref()
            .is_some_and(|i| i.send(line.to_owned()).is_ok());
        if sent { Ok(()) } else { Err(self.closed()) }
    }

    fn recv(&mut self, wait: Duration) -> Result<Option<String>, String> {
        match self.lines.recv_timeout(wait) {
            Ok(line) => Ok(Some(line)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(self.closed()),
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.input = None;
        // It may still be saving the session.
        let until = Instant::now() + EXIT_GRACE;
        while matches!(self.child.try_wait(), Ok(None)) && Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        if matches!(self.child.try_wait(), Ok(None)) {
            kill_tree(&mut self.child);
        }
        RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_file_gets_the_mcp_config_as_a_file() {
        let mut args = vec!["--mcp-config".to_owned(), r#"{"a":"b"}"#.to_owned()];
        let file = config_file(&mut args, "--mcp-config").unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(&args[1]).unwrap(), r#"{"a":"b"}"#);
        drop(file);
        assert!(!Path::new(&args[1]).exists());
    }

    #[cfg(windows)]
    #[test]
    fn lines_go_in_and_out_of_a_process() {
        let cli = SystemCli::new("cmd.exe".into());
        let args = ["/c".to_owned(), "echo hi".to_owned()];
        let mut echo = cli.open(&args, &std::env::temp_dir()).unwrap();
        let line = echo.recv(Duration::from_secs(10)).unwrap();
        assert_eq!(line.as_deref(), Some("hi"));
        assert!(echo.recv(Duration::from_secs(10)).is_err());
    }
}
