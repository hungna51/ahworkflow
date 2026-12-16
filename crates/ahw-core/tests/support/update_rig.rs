//! Rig for the G6 update tests: a local HTTP server that plays a fixed set of
//! routes (and counts hits), a throw-away minisign key pair, and a helper that
//! builds a signed release. No test ever talks to the real network.
#![allow(dead_code)] // each test binary uses a different part

use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ahw_core::update::Manifest;
use minisign::{KeyAlgorithm, KeyPair};
use sha2::{Digest, Sha256};

/// What the server does for one path.
#[derive(Clone)]
pub enum Route {
    /// 200 with this body.
    Ok(Vec<u8>),
    /// This status and an empty body.
    Status(u16),
    /// 302 to this location (path on the same server, or a full URL).
    Redirect(String),
    /// Promises a longer body, sends this much, then closes (a broken transfer).
    Cut(Vec<u8>),
    /// Waits, then answers 200 with this body.
    Slow(Duration, Vec<u8>),
}

pub struct Server {
    pub base: String,
    hits: Arc<Mutex<HashMap<String, usize>>>,
}

impl Server {
    pub fn start(routes: Vec<(&str, Route)>) -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes: HashMap<String, Route> = routes
            .into_iter()
            .map(|(p, r)| (p.to_string(), r))
            .collect();
        let hits = Arc::new(Mutex::new(HashMap::new()));
        let (routes, h2, base2) = (Arc::new(routes), hits.clone(), base.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (routes, hits, base) = (routes.clone(), h2.clone(), base2.clone());
                std::thread::spawn(move || serve(stream, &routes, &hits, &base));
            }
        });
        Server { base, hits }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    /// How many requests reached `path`.
    pub fn hits(&self, path: &str) -> usize {
        *self.hits.lock().unwrap().get(path).unwrap_or(&0)
    }

    pub fn total_hits(&self) -> usize {
        self.hits.lock().unwrap().values().sum()
    }
}

fn serve(
    mut s: TcpStream,
    routes: &HashMap<String, Route>,
    hits: &Mutex<HashMap<String, usize>>,
    base: &str,
) {
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    while !buf.ends_with(b"\r\n\r\n") {
        if s.read(&mut byte).unwrap_or(0) == 0 {
            return;
        }
        buf.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&buf).to_string();
    let path = head
        .lines()
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("/")
        .to_string();
    *hits.lock().unwrap().entry(path.clone()).or_insert(0) += 1;
    let reply = |s: &mut TcpStream, status: &str, extra: &str, len: usize, body: &[u8]| {
        let head = format!(
            "HTTP/1.1 {status}\r\n{extra}Content-Length: {len}\r\nConnection: close\r\n\r\n"
        );
        let _ = s.write_all(head.as_bytes());
        let _ = s.write_all(body);
    };
    match routes.get(&path) {
        None => reply(&mut s, "404 Not Found", "", 0, b""),
        Some(Route::Ok(b)) => reply(&mut s, "200 OK", "", b.len(), b),
        Some(Route::Status(c)) => reply(&mut s, &format!("{c} X"), "", 0, b""),
        Some(Route::Redirect(to)) => {
            let to = if to.starts_with('/') {
                format!("{base}{to}")
            } else {
                to.clone()
            };
            reply(&mut s, "302 Found", &format!("Location: {to}\r\n"), 0, b"");
        }
        Some(Route::Cut(b)) => reply(&mut s, "200 OK", "", b.len() + 100_000, b),
        Some(Route::Slow(d, b)) => {
            std::thread::sleep(*d);
            reply(&mut s, "200 OK", "", b.len(), b);
        }
    }
}

/// A throw-away minisign key pair.
pub struct Keys {
    pair: KeyPair,
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            pair: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(),
        }
    }

    /// The base64 line of the public key (what the app embeds).
    pub fn public(&self) -> String {
        self.pair.pk.to_base64()
    }

    /// Content of the `.minisig` file for `data`.
    pub fn sign(&self, data: &[u8]) -> String {
        minisign::sign(
            Some(&self.pair.pk),
            &self.pair.sk,
            Cursor::new(data),
            Some("g6 test"),
            Some("g6 test"),
        )
        .unwrap()
        .into_string()
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A manifest for `installer` bytes, correctly hashed and signed by `keys`.
pub fn manifest_for(version: &str, installer: &[u8], url: &str, keys: &Keys) -> Manifest {
    Manifest {
        version: version.into(),
        pub_date: Some("2026-12-20T09:00:00Z".into()),
        notes: "- Thêm cập nhật tự động".into(),
        url: url.into(),
        sha256: sha256_hex(installer),
        signature: keys.sign(installer),
    }
}

/// `latest.json` text for `m`.
pub fn manifest_json(m: &Manifest) -> String {
    serde_json::json!({
        "version": m.version,
        "pub_date": m.pub_date,
        "notes": m.notes,
        "url": m.url,
        "sha256": m.sha256,
        "signature": m.signature,
    })
    .to_string()
}
