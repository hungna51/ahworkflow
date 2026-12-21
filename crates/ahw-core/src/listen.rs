//! A plugin's listener (G7 plan K2): one child process kept running while a workflow that
//! uses the plugin runs. Both sides trade JSON lines: the engine writes to its stdin and
//! reads its stdout; its stderr goes to a log file with the plugin's secrets hidden.

use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::plugin::{Listen, bind_to_job, kill_tree};
use crate::plugin_settings::ProcessEnv;

/// A line from the listener longer than this is dropped (spec item 6).
const LINE_LIMIT: usize = 1 << 20;
/// The log file never grows past this (spec item 39).
const LOG_LIMIT: usize = 1 << 20;
/// Lines waiting to be written to a listener that does not read: more means it hangs.
const OUTBOX: usize = 10_000;
/// How long a listener gets to leave after its stdin closes (spec item 8).
const STOP_WAIT: Duration = Duration::from_secs(5);
/// Last stderr lines kept to say why a listener ended.
const TAIL_LINES: usize = 5;

/// `runs/listen/<plugin>.log`: the listener's stderr and the engine's notes about it.
struct Log {
    path: PathBuf,
    secrets: Vec<String>,
    /// The newest lines; the lock also keeps two writers from mixing in the file.
    tail: Mutex<VecDeque<String>>,
    /// The log file kept open with its size, so a line costs one write, not an open.
    file: Mutex<Option<(fs::File, usize)>>,
}

impl Log {
    fn write(&self, text: &str) {
        let text =
            (self.secrets.iter()).fold(text.to_owned(), |t, s| crate::ai::provider::redact(&t, s));
        let mut tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            tail.push_back(line.chars().take(500).collect());
            if tail.len() > TAIL_LINES {
                tail.pop_front();
            }
        }
        // A log that cannot be written must not stop the listener.
        let _ = self.append(text.as_bytes());
    }

    /// `shortcut:` a full file is cut to its newest half, so it holds between 0.5 and
    /// 1 MB rather than exactly the last 1 MB; keep a ring if the exact size matters.
    fn append(&self, bytes: &[u8]) -> io::Result<()> {
        let mut slot = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        let (file, size) = match &mut *slot {
            Some(open) => open,
            empty => {
                let file = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)?;
                let size = fs::metadata(&self.path).map_or(0, |m| m.len() as usize);
                empty.insert((file, size))
            }
        };
        if *size + bytes.len() > LOG_LIMIT {
            let mut all = fs::read(&self.path).unwrap_or_default();
            all.extend_from_slice(bytes);
            // The handle is reopened on the next line, so it follows the rewritten file.
            *slot = None;
            return fs::write(&self.path, &all[all.len().saturating_sub(LOG_LIMIT / 2)..]);
        }
        file.write_all(bytes)?;
        *size += bytes.len();
        Ok(())
    }

    fn tail(&self) -> String {
        let tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner);
        tail.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

/// Reads up to a newline or `limit` bytes into `buf`; `false` at the end of the stream.
fn read_piece(r: &mut impl BufRead, buf: &mut Vec<u8>, limit: usize) -> bool {
    buf.clear();
    matches!(r.take(limit as u64).read_until(b'\n', buf), Ok(n) if n > 0)
}

fn pump_stderr(pipe: impl Read, log: &Log) {
    let (mut r, mut buf) = (BufReader::new(pipe), Vec::new());
    while read_piece(&mut r, &mut buf, 64 << 10) {
        log.write(&String::from_utf8_lossy(&buf));
    }
}

/// Sends on every line that is a JSON object; anything else is noted in the log and dropped.
fn pump_stdout(pipe: impl Read, lines: &mpsc::Sender<Value>, log: &Log) {
    let (mut r, mut buf) = (BufReader::new(pipe), Vec::new());
    while read_piece(&mut r, &mut buf, LINE_LIMIT + 1) {
        if buf.len() > LINE_LIMIT && !buf.ends_with(b"\n") {
            // Skip the rest of the long line.
            while read_piece(&mut r, &mut buf, 64 << 10) && !buf.ends_with(b"\n") {}
            log.write("ahw: ignored a line longer than 1 MB\n");
            continue;
        }
        let text = String::from_utf8_lossy(&buf);
        match serde_json::from_str::<Value>(text.trim()) {
            _ if text.trim().is_empty() => {}
            Ok(line @ Value::Object(_)) => {
                if lines.send(line).is_err() {
                    return;
                }
            }
            _ => log.write("ahw: ignored a line that is not a JSON object\n"),
        }
    }
}

/// A job object of its own, so a helper the listener started dies with it even after the
/// listener itself has exited (spec N3). Nested in the app-wide one of `bind_to_job`.
#[cfg(windows)]
fn own_job(child: &Child) -> Option<win32job::Job> {
    use std::os::windows::io::AsRawHandle;
    let job = win32job::Job::create().ok()?;
    let mut info = job.query_extended_limit_info().ok()?;
    info.limit_kill_on_job_close();
    job.set_extended_limit_info(&info).ok()?;
    job.assign_process(child.as_raw_handle() as isize).ok()?;
    Some(job)
}

/// A running listener. Dropping it without [`Listener::stop`] closes its stdin.
pub(crate) struct Listener {
    child: Child,
    /// `None` once stopping: the writer thread ends and the child's stdin closes.
    out: Option<SyncSender<String>>,
    lines: Receiver<Value>,
    log: Arc<Log>,
    stderr: JoinHandle<()>,
    // shortcut: no job object off Windows, so a helper outlives a listener that exited by
    // itself there; add a process group when the app ships on another system.
    #[cfg(windows)]
    _job: Option<win32job::Job>,
}

impl Listener {
    /// Starts `listen.command` in the plugin folder with `env`; stderr goes to `log`.
    pub(crate) fn start(listen: &Listen, env: ProcessEnv, log: &Path) -> Result<Self, String> {
        let (program, args) =
            (listen.command.split_first()).ok_or("the listen command is empty")?;
        if let Some(dir) = log.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let mut child = Command::new(program)
            .args(args)
            .envs(env.vars)
            .current_dir(&listen.dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start `{program}`: {e}"))?;
        bind_to_job(&child);
        #[cfg(windows)]
        let job = own_job(&child);
        let log = Arc::new(Log {
            path: log.to_owned(),
            secrets: env.secrets,
            tail: Mutex::new(VecDeque::new()),
            file: Mutex::new(None),
        });
        let mut pipe = child.stdin.take().expect("stdin is piped");
        let (out, outbox) = mpsc::sync_channel::<String>(OUTBOX);
        // Written on a thread so a listener that does not read cannot block the engine.
        thread::spawn(move || {
            for line in outbox {
                if pipe
                    .write_all(line.as_bytes())
                    .and_then(|()| pipe.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (tx, lines) = mpsc::channel();
        let (stdout, l) = (
            child.stdout.take().expect("stdout is piped"),
            Arc::clone(&log),
        );
        thread::spawn(move || pump_stdout(stdout, &tx, &l));
        let (stderr, l) = (
            child.stderr.take().expect("stderr is piped"),
            Arc::clone(&log),
        );
        let stderr = thread::spawn(move || pump_stderr(stderr, &l));
        Ok(Self {
            child,
            out: Some(out),
            lines,
            log,
            stderr,
            #[cfg(windows)]
            _job: job,
        })
    }

    /// Queues one line for the listener; `false` when it has stopped reading.
    pub(crate) fn send(&self, line: &Value) -> bool {
        (self.out.as_ref()).is_some_and(|out| out.try_send(format!("{line}\n")).is_ok())
    }

    /// The next line the listener sent, if one is waiting.
    pub(crate) fn next(&self) -> Option<Value> {
        self.lines.try_recv().ok()
    }

    /// Writes a line of the engine's own into the listener's log.
    pub(crate) fn note(&self, text: &str) {
        self.log.write(&format!("ahw: {text}\n"));
    }

    /// If the listener has ended: its exit code and the last lines of its stderr.
    pub(crate) fn exited(&mut self) -> Option<(Option<i32>, String)> {
        let status = self.child.try_wait().ok()??;
        // Its last words may still be on the way to the log.
        let end = Instant::now() + Duration::from_millis(500);
        while !self.stderr.is_finished() && Instant::now() < end {
            thread::sleep(Duration::from_millis(10));
        }
        Some((status.code(), self.log.tail()))
    }

    /// Closes the listener's stdin, gives it [`STOP_WAIT`] to leave, then kills its tree.
    pub(crate) fn stop(mut self) {
        self.out = None;
        let end = Instant::now() + STOP_WAIT;
        while Instant::now() < end {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        kill_tree(&mut self.child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_hides_secrets_and_stays_under_the_limit() {
        let tmp = tempfile::tempdir().unwrap();
        let log = Log {
            path: tmp.path().join("p.log"),
            secrets: vec!["s3cret".to_owned()],
            tail: Mutex::new(VecDeque::new()),
            file: Mutex::new(None),
        };
        log.write("token s3cret here\n");
        for _ in 0..40 {
            log.write(&format!("{}\n", "x".repeat(64 << 10)));
            assert!(fs::metadata(&log.path).unwrap().len() <= LOG_LIMIT as u64);
        }
        log.write("last line\n");
        let text = fs::read_to_string(&log.path).unwrap();
        assert!(text.ends_with("last line\n") && !text.contains("s3cret"));
        assert_eq!(log.tail().lines().last(), Some("last line"));
    }

    #[test]
    fn stdout_keeps_json_objects_and_drops_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let log = Log {
            path: tmp.path().join("p.log"),
            secrets: Vec::new(),
            tail: Mutex::new(VecDeque::new()),
            file: Mutex::new(None),
        };
        let long = "y".repeat(2 << 20);
        let input = format!("not json\n[1]\n{long}\n\n{{\"job\":1}}\n{{\"a\":2}}");
        let (tx, rx) = mpsc::channel();
        pump_stdout(input.as_bytes(), &tx, &log);
        let got: Vec<Value> = rx.try_iter().collect();
        assert_eq!(
            got,
            [serde_json::json!({"job": 1}), serde_json::json!({"a": 2})]
        );
        let text = fs::read_to_string(&log.path).unwrap();
        assert_eq!(text.matches("not a JSON object").count(), 2, "{text}");
        assert_eq!(text.matches("longer than 1 MB").count(), 1, "{text}");
    }
}
