//! The server the phones talk to (G33). It listens on the Tailscale address only, and everything
//! but the page itself needs the key of a paired phone.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use ahw_core::phone::{Phone, Phones};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tiny_http::{Header, Method, Request, Response, Server};

use super::api::{Act, Api};
use crate::strings::t;

const BODY_MAX: usize = 256 * 1024;
/// Most requests answered at once.
const AT_ONCE: usize = 32;
/// How soon a server that was told to stop does.
const STOP_WITHIN: Duration = Duration::from_millis(300);

const INDEX: &str = include_str!("../../assets/phone/index.html");
const PAIR: &str = include_str!("../../assets/phone/ghep.html");
const SCRIPT: &str = include_str!("../../assets/phone/app.js");
const PAIR_SCRIPT: &str = include_str!("../../assets/phone/ghep.js");
const STYLE: &str = include_str!("../../assets/phone/app.css");
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
    img-src 'self' blob: data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// What the server asks the app; the app itself is [`Api`].
pub trait Back: Send + Sync {
    fn look(&self) -> Value;
    fn session(&self, id: &str, most: usize) -> Result<Value, String>;
    fn picture(&self, id: &str, name: &str) -> Option<Arc<str>>;
    fn act(&self, act: &Act, phone: &str) -> Result<Value, String>;
}

impl Back for Api {
    fn look(&self) -> Value {
        self.look()
    }
    fn session(&self, id: &str, most: usize) -> Result<Value, String> {
        self.session(id, most)
    }
    fn picture(&self, id: &str, name: &str) -> Option<Arc<str>> {
        self.picture(id, name)
    }
    fn act(&self, act: &Act, phone: &str) -> Result<Value, String> {
        self.act(act, phone)
    }
}

pub struct Ctx {
    pub phones: Arc<Phones>,
    pub back: Box<dyn Back>,
    /// The app for the phone, beside the program.
    pub apk: PathBuf,
    pub now: fn() -> u64,
}

/// Addresses of a tailnet: 100.64.0.0/10.
pub fn in_tailnet(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// The parts of a request an answer depends on.
struct Ask<'a> {
    get: bool,
    path: &'a str,
    header: &'a dyn Fn(&str) -> Option<String>,
    body: &'a [u8],
}

struct Reply {
    status: u16,
    kind: &'static str,
    body: Vec<u8>,
}

impl Reply {
    fn text(kind: &'static str, body: &str) -> Self {
        Self {
            status: 200,
            kind,
            body: body.as_bytes().to_vec(),
        }
    }

    fn json(status: u16, body: &Value) -> Self {
        Self {
            status,
            kind: "application/json; charset=utf-8",
            body: body.to_string().into_bytes(),
        }
    }

    fn error(status: u16, words: &str) -> Self {
        Self::json(status, &json!({ "loi": words }))
    }
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, Reply> {
    serde_json::from_slice(body).map_err(|_| Reply::error(400, t("phone.bad_ask")))
}

/// `now`, or only its mark when the phone already has the same.
fn news(now: Value, had: Option<&str>) -> Reply {
    let mut h = DefaultHasher::new();
    now.to_string().hash(&mut h);
    let mark = format!("{:x}", h.finish());
    if had == Some(&mark) {
        return Reply::json(200, &json!({ "v": mark, "nguyen": true }));
    }
    let mut now = now;
    now["v"] = mark.into();
    Reply::json(200, &now)
}

fn page(ask: &Ask, ctx: &Ctx) -> Option<Reply> {
    if !ask.get {
        return None;
    }
    Some(match ask.path {
        "/" => Reply::text("text/html; charset=utf-8", INDEX),
        "/ghep" => Reply::text("text/html; charset=utf-8", PAIR),
        "/app.js" => Reply::text("text/javascript; charset=utf-8", SCRIPT),
        "/ghep.js" => Reply::text("text/javascript; charset=utf-8", PAIR_SCRIPT),
        "/app.css" => Reply::text("text/css; charset=utf-8", STYLE),
        "/ahw.apk" => match std::fs::read(&ctx.apk) {
            Ok(body) => Reply {
                status: 200,
                kind: "application/vnd.android.package-archive",
                body,
            },
            Err(_) => Reply::error(404, t("phone.no_apk")),
        },
        _ => return None,
    })
}

fn handle(ctx: &Ctx, ask: &Ask) -> Reply {
    if let Some(page) = page(ask, ctx) {
        return page;
    }
    if ask.get || !ask.path.starts_with("/api/") {
        return Reply::error(404, t("phone.no_page"));
    }
    api(ctx, ask).unwrap_or_else(|e| e)
}

fn known(ctx: &Ctx, ask: &Ask) -> Result<Phone, Reply> {
    let bearer = (ask.header)("Authorization");
    (bearer.as_deref())
        .and_then(|b| b.strip_prefix("Bearer "))
        .and_then(|b| ctx.phones.check(b, (ctx.now)()))
        .ok_or_else(|| Reply::error(401, t("phone.unknown")))
}

/// Whether the phone showed a finger for exactly this body.
fn finger(ctx: &Ctx, ask: &Ask, phone: &Phone) -> bool {
    let (Some(nonce), Some(signature)) = ((ask.header)("X-AHW-So"), (ask.header)("X-AHW-Ky"))
    else {
        return false;
    };
    (ctx.phones).signed(&phone.id, &nonce, ask.body, &signature, (ctx.now)())
}

fn api(ctx: &Ctx, ask: &Ask) -> Result<Reply, Reply> {
    #[derive(Deserialize)]
    struct Pair {
        ma: String,
        ten: String,
        khoa: String,
    }
    #[derive(Deserialize)]
    struct Look {
        #[serde(default)]
        id: String,
        #[serde(default)]
        dong: usize,
        #[serde(default)]
        ten: String,
        v: Option<String>,
    }
    if ask.path == "/api/ghep" {
        let p: Pair = read(ask.body)?;
        return match ctx.phones.pair(&p.ma, &p.ten, &p.khoa, (ctx.now)()) {
            Ok(made) => Ok(Reply::json(
                200,
                &json!({ "khoa": format!("{}.{}", made.id, made.key) }),
            )),
            Err(e) => Err(Reply::error(403, &e.to_string())),
        };
    }
    let phone = known(ctx, ask)?;
    match ask.path {
        "/api/so" => {
            let nonce = ctx.phones.nonce(&phone.id, (ctx.now)());
            Ok(Reply::json(200, &json!({ "so": nonce })))
        }
        "/api/xem" => {
            let look: Look = read(ask.body)?;
            Ok(news(ctx.back.look(), look.v.as_deref()))
        }
        "/api/phien" => {
            let look: Look = read(ask.body)?;
            let found = ctx.back.session(&look.id, look.dong);
            let found = found.map_err(|e| Reply::error(409, &e))?;
            Ok(news(found, look.v.as_deref()))
        }
        "/api/hinh" => {
            let look: Look = read(ask.body)?;
            let picture = ctx.back.picture(&look.id, &look.ten);
            let picture = picture.ok_or_else(|| Reply::error(404, t("phone.no_picture")))?;
            Ok(Reply::json(200, &json!({ "hinh": &*picture })))
        }
        "/api/lam" => {
            let act: Act = read(ask.body)?;
            if act.needs_finger() && !finger(ctx, ask, &phone) {
                return Err(Reply::error(403, t("phone.finger")));
            }
            let done = ctx.back.act(&act, &phone.name);
            let done = done.map_err(|e| Reply::error(409, &e))?;
            Ok(Reply::json(200, &done))
        }
        "/api/go" => match ctx.phones.remove(&phone.id) {
            Ok(()) => Ok(Reply::json(200, &json!({ "xong": true }))),
            Err(e) => Err(Reply::error(500, &e.to_string())),
        },
        _ => Err(Reply::error(404, t("phone.no_page"))),
    }
}

fn headers(kind: &str) -> Vec<Header> {
    [
        ("Content-Type", kind),
        ("Cache-Control", "no-store"),
        ("Content-Security-Policy", POLICY),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
    ]
    .iter()
    .filter_map(|(k, v)| Header::from_bytes(k.as_bytes(), v.as_bytes()).ok())
    .collect()
}

fn serve_one(ctx: &Ctx, mut request: Request) {
    let mut body = Vec::new();
    let read = (request.as_reader())
        .take(BODY_MAX as u64 + 1)
        .read_to_end(&mut body);
    let reply = if read.is_err() {
        Reply::error(400, t("phone.bad_ask"))
    } else if body.len() > BODY_MAX {
        Reply::error(413, t("phone.bad_ask"))
    } else {
        let header = |name: &str| {
            (request.headers().iter())
                .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
                .map(|h| h.value.as_str().to_owned())
        };
        let path = request.url().split(['?', '#']).next().unwrap_or_default();
        handle(
            ctx,
            &Ask {
                get: *request.method() == Method::Get,
                path,
                header: &header,
                body: &body,
            },
        )
    };
    let mut response = Response::from_data(reply.body).with_status_code(reply.status);
    for h in headers(reply.kind) {
        response.add_header(h);
    }
    // The phone may have gone; there is nobody to tell.
    let _ = request.respond(response);
}

/// A server that runs until it is dropped.
pub struct Running {
    pub at: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Serves on `listener`; callers whose address `lets` refuses get no answer.
pub fn run(
    listener: TcpListener,
    ctx: Arc<Ctx>,
    lets: fn(Ipv4Addr) -> bool,
) -> Result<Running, String> {
    let at = listener.local_addr().map_err(|e| e.to_string())?;
    let server = Server::from_listener(listener, None).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    std::thread::spawn(move || {
        let busy = Arc::new(AtomicUsize::new(0));
        while !stopped.load(Ordering::SeqCst) {
            let Ok(Some(request)) = server.recv_timeout(STOP_WITHIN) else {
                continue;
            };
            let from = request.remote_addr().map(SocketAddr::ip);
            if !matches!(from, Some(IpAddr::V4(ip)) if lets(ip)) {
                let _ = request.respond(Response::empty(403));
                continue;
            }
            if busy.fetch_add(1, Ordering::SeqCst) >= AT_ONCE {
                busy.fetch_sub(1, Ordering::SeqCst);
                let _ = request.respond(Response::empty(503));
                continue;
            }
            let (ctx, busy) = (Arc::clone(&ctx), Arc::clone(&busy));
            std::thread::spawn(move || {
                struct Done(Arc<AtomicUsize>);
                impl Drop for Done {
                    fn drop(&mut self) {
                        self.0.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                let _done = Done(busy);
                serve_one(&ctx, request);
            });
        }
    });
    Ok(Running { at, stop })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpStream;
    use std::sync::Mutex;

    struct Fake(Arc<Mutex<Vec<Act>>>);

    impl Back for Fake {
        fn look(&self) -> Value {
            json!({ "phien": [] })
        }
        fn session(&self, id: &str, _: usize) -> Result<Value, String> {
            if id == "don:co" {
                Ok(json!({ "ten": "AB-7" }))
            } else {
                Err("hết".into())
            }
        }
        fn picture(&self, _: &str, _: &str) -> Option<Arc<str>> {
            None
        }
        fn act(&self, act: &Act, _: &str) -> Result<Value, String> {
            self.0.lock().unwrap().push(act.clone());
            Ok(json!({ "xong": true }))
        }
    }

    struct Rig {
        _dir: tempfile::TempDir,
        running: Option<Running>,
        at: SocketAddr,
        phones: Arc<Phones>,
        done: Arc<Mutex<Vec<Act>>>,
        pair: EcdsaKeyPair,
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    impl Rig {
        fn new(lets: fn(Ipv4Addr) -> bool) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let phones = Arc::new(Phones::open(dir.path()).unwrap());
            let done = Arc::new(Mutex::new(Vec::new()));
            let ctx = Ctx {
                phones: Arc::clone(&phones),
                back: Box::new(Fake(Arc::clone(&done))),
                apk: dir.path().join("khong-co.apk"),
                now: || 1_000,
            };
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let running = run(listener, Arc::new(ctx), lets).unwrap();
            let rng = SystemRandom::new();
            let alg = &ECDSA_P256_SHA256_ASN1_SIGNING;
            let doc = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
            Self {
                _dir: dir,
                at: running.at,
                running: Some(running),
                phones,
                done,
                pair: EcdsaKeyPair::from_pkcs8(alg, doc.as_ref(), &rng).unwrap(),
            }
        }

        fn send(&self, head: &str, more: &[(&str, &str)], body: &str) -> (u16, String) {
            let mut s = TcpStream::connect(self.at).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut text = format!("{head} HTTP/1.1\r\nHost: a\r\nConnection: close\r\n");
            for (k, v) in more {
                text += &format!("{k}: {v}\r\n");
            }
            text += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
            // The server may answer and close before it took a long body.
            let _ = s.write_all(text.as_bytes());
            let mut r = BufReader::new(s);
            let mut first = String::new();
            r.read_line(&mut first).unwrap();
            let status = first.split(' ').nth(1).unwrap().parse().unwrap();
            let mut rest = String::new();
            let _ = r.read_to_string(&mut rest);
            (status, rest)
        }

        fn paired(&self) -> String {
            let code = self.phones.begin(1_000);
            let point = hex(self.pair.public_key().as_ref());
            let body = json!({ "ma": code, "ten": "Máy thử", "khoa": point }).to_string();
            let (status, rest) = self.send("POST /api/ghep", &[], &body);
            assert_eq!(status, 200, "{rest}");
            let said: Value = serde_json::from_str(rest.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            format!("Bearer {}", said["khoa"].as_str().unwrap())
        }
    }

    fn all(_: Ipv4Addr) -> bool {
        true
    }

    #[test]
    fn nothing_but_the_page_is_told_without_a_key() {
        let rig = Rig::new(all);
        let (status, page) = rig.send("GET /", &[], "");
        assert_eq!(status, 200);
        assert!(page.contains("Content-Security-Policy: default-src 'none'"));
        for path in ["/api/xem", "/api/phien", "/api/lam", "/api/so", "/api/hinh"] {
            assert_eq!(
                rig.send(&format!("POST {path}"), &[], "{}").0,
                401,
                "{path}"
            );
            let wrong = [("Authorization", "Bearer a.b")];
            assert_eq!(rig.send(&format!("POST {path}"), &wrong, "{}").0, 401);
        }
        assert_eq!(rig.send("GET /api/xem", &[], "").0, 404);
        assert_eq!(rig.send("GET /../settings.json", &[], "").0, 404);
        assert_eq!(rig.send("GET /ahw.apk", &[], "").0, 404);
        let pair = json!({ "ma": "sai", "ten": "", "khoa": "00" }).to_string();
        assert_eq!(rig.send("POST /api/ghep", &[], &pair).0, 403);
    }

    #[test]
    fn a_send_needs_a_finger_once_for_each_time() {
        let rig = Rig::new(all);
        let key = rig.paired();
        let auth = ("Authorization", key.as_str());
        let body = json!({ "viec": "gui", "id": "don:co", "gui": "1" }).to_string();
        assert_eq!(rig.send("POST /api/lam", &[auth], &body).0, 403);

        let (_, rest) = rig.send("POST /api/so", &[auth], "{}");
        let said: Value = serde_json::from_str(rest.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        let nonce = said["so"].as_str().unwrap();
        let sign = |body: &str| {
            let said = format!("{nonce}\n{body}");
            hex((rig
                .pair
                .sign(&SystemRandom::new(), said.as_bytes())
                .unwrap())
            .as_ref())
        };
        let signature = sign(&body);
        let signed = [auth, ("X-AHW-So", nonce), ("X-AHW-Ky", &signature)];
        assert_eq!(rig.send("POST /api/lam", &signed, &body).0, 200);
        assert_eq!(rig.send("POST /api/lam", &signed, &body).0, 403, "replayed");
        assert_eq!(rig.done.lock().unwrap().len(), 1);

        let stop = json!({ "viec": "dung", "id": "don:co" }).to_string();
        assert_eq!(rig.send("POST /api/lam", &[auth], &stop).0, 200);
    }

    #[test]
    fn the_same_answer_is_sent_once_and_a_lost_session_is_told() {
        let rig = Rig::new(all);
        let key = rig.paired();
        let auth = [("Authorization", key.as_str())];
        let (_, rest) = rig.send("POST /api/phien", &auth, r#"{"id":"don:co"}"#);
        let said: Value = serde_json::from_str(rest.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(said["ten"], "AB-7");
        let again = json!({ "id": "don:co", "v": said["v"] }).to_string();
        assert!((rig.send("POST /api/phien", &auth, &again).1).contains("nguyen"));
        let (status, rest) = rig.send("POST /api/phien", &auth, r#"{"id":"don:mat"}"#);
        assert_eq!((status, rest.contains("hết")), (409, true));
        assert_eq!(rig.send("POST /api/phien", &auth, "{hỏng").0, 400);
        let long = "x".repeat(BODY_MAX + 10);
        assert_eq!(rig.send("POST /api/phien", &auth, &long).0, 413);

        assert_eq!(rig.send("POST /api/go", &auth, "{}").0, 200);
        assert_eq!(rig.send("POST /api/xem", &auth, "{}").0, 401, "removed");
    }

    #[test]
    fn only_a_tailnet_address_is_answered_and_a_stopped_server_is_gone() {
        let mut rig = Rig::new(in_tailnet);
        assert_eq!(rig.send("GET /", &[], "").0, 403);
        rig.running = None;
        std::thread::sleep(STOP_WITHIN * 4);
        let end = TcpStream::connect_timeout(&rig.at, Duration::from_millis(500));
        assert!(end.is_err(), "the port is closed");

        assert!(in_tailnet(Ipv4Addr::new(100, 64, 0, 1)));
        assert!(in_tailnet(Ipv4Addr::new(100, 127, 255, 1)));
        assert!(!in_tailnet(Ipv4Addr::new(100, 128, 0, 1)));
        assert!(!in_tailnet(Ipv4Addr::new(192, 168, 1, 5)));
    }
}
