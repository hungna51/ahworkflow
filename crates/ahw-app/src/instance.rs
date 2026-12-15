//! One main window (G2 V37): a second start asks the running app to come to the front, then exits.
//!
//! The running app listens on a free local port and writes it to a file in the data folder.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

const FOCUS: &str = "focus\n";
const OK: &str = "ok\n";
const WAIT: Duration = Duration::from_secs(2);

/// Asks the app whose port is in `port_file` to come to the front. True once it answered.
pub fn ask_running(port_file: &Path) -> bool {
    let Some(port) = fs::read_to_string(port_file)
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
    else {
        return false;
    };
    let Ok(mut stream) =
        TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), WAIT)
    else {
        return false;
    };
    let mut answer = String::new();
    stream.set_read_timeout(Some(WAIT)).is_ok()
        && stream.write_all(FOCUS.as_bytes()).is_ok()
        && BufReader::new(stream).read_line(&mut answer).is_ok()
        && answer == OK
}

/// Becomes the running app: listens on a free local port and writes it to `port_file`.
// shortcut: two starts in the same instant can both listen, until a named lock is worth adding.
pub fn listen(port_file: &Path) -> io::Result<TcpListener> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    if let Some(dir) = port_file.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(port_file, listener.local_addr()?.port().to_string())?;
    Ok(listener)
}

/// Answers every later start: calls `focus`, then tells it the window is coming up.
pub fn serve(listener: TcpListener, focus: impl Fn()) {
    for mut stream in listener.incoming().flatten() {
        let mut line = String::new();
        if stream.set_read_timeout(Some(WAIT)).is_ok()
            && BufReader::new(&stream).read_line(&mut line).is_ok()
            && line == FOCUS
        {
            focus();
            let _ = stream.write_all(OK.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn a_second_start_reaches_the_running_app_and_a_stale_file_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("AHWorkflow").join("instance.port");
        assert!(!ask_running(&file), "no file: nothing is running");

        let listener = listen(&file).unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || serve(listener, move || tx.send(()).unwrap()));
        assert!(ask_running(&file));
        rx.recv_timeout(WAIT)
            .expect("the running app was asked to focus");

        // A port nobody answers on, as after a crash.
        let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        fs::write(&file, gone.local_addr().unwrap().port().to_string()).unwrap();
        drop(gone);
        assert!(!ask_running(&file));
    }
}
