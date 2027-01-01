//! The phones and tablets that may drive this app (G33): pairing with a one-time code, one key per
//! device, and the signature a device makes only after the user's finger or screen lock.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::write_atomic;

/// How long a pairing code lives.
pub const CODE_LIFE_MS: u64 = 5 * 60 * 1000;
/// How long a number to sign lives.
pub const NONCE_LIFE_MS: u64 = 60 * 1000;
const MOST_NONCES: usize = 64;
const NAME_MAX: usize = 60;
/// An uncompressed P-256 point.
const POINT_LEN: usize = 65;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phone {
    pub id: String,
    pub name: String,
    /// SHA-256 of the device's key; the key itself is only on the device.
    key_hash: String,
    /// Hex of the P-256 point whose private half never leaves the device.
    public_key: String,
    pub paired_ms: u64,
    #[serde(default)]
    pub seen_ms: u64,
}

/// What a device gets once, when it is paired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    pub id: String,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PairError {
    #[error("Mã ghép sai, đã dùng hoặc đã hết hạn. Tạo mã mới trên máy tính.")]
    Code,
    #[error("Thiết bị gửi khóa không đúng dạng.")]
    PublicKey,
    #[error("Không lưu được thiết bị: {0}")]
    Save(String),
}

#[derive(Default)]
struct State {
    phones: Vec<Phone>,
    /// The hash of the one code that is open, and when it was made.
    code: Option<(String, u64)>,
    /// The number, whose it is, and when it was made.
    nonces: HashMap<String, (String, u64)>,
}

pub struct Phones {
    file: PathBuf,
    state: Mutex<State>,
}

fn random_hex() -> String {
    let mut bytes = [0u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .expect("the system gives random bytes");
    hex(&bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).ok())
        .collect()
}

/// Secrets are random and compared by their hash, so the time a comparison takes tells nothing.
fn hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes()))
}

/// Whether `signature` over `nonce`, a line break and `body` is of the key with this point.
fn good(public_key: &str, nonce: &str, body: &[u8], signature: &str) -> bool {
    let (Some(point), Some(signature)) = (unhex(public_key), unhex(signature)) else {
        return false;
    };
    let said = [nonce.as_bytes(), b"\n", body].concat();
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, point)
        .verify(&said, &signature)
        .is_ok()
}

fn fresh(made_ms: u64, now_ms: u64, life_ms: u64) -> bool {
    now_ms.saturating_sub(made_ms) < life_ms
}

impl Phones {
    /// Reads the devices kept in `dir`. A file that cannot be read is an error: taken for an empty
    /// one, the next pairing would write over it.
    pub fn open(dir: &Path) -> io::Result<Self> {
        let file = dir.join("dien-thoai.json");
        let phones = match fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(e),
        };
        let state = State {
            phones,
            ..State::default()
        };
        Ok(Self {
            file,
            state: Mutex::new(state),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn save(&self, phones: &[Phone]) -> io::Result<()> {
        write_atomic(&self.file, &serde_json::to_vec_pretty(phones)?)
    }

    /// Opens a new pairing code; the one before stops working.
    pub fn begin(&self, now_ms: u64) -> String {
        let code = random_hex();
        self.lock().code = Some((hash(&code), now_ms));
        code
    }

    /// Ends the open pairing code.
    pub fn end(&self) {
        self.lock().code = None;
    }

    /// Pairs the device that read the code; `public_key` is the hex of its P-256 point.
    pub fn pair(
        &self,
        code: &str,
        name: &str,
        public_key: &str,
        now_ms: u64,
    ) -> Result<Paired, PairError> {
        let point = unhex(public_key).filter(|p| p.len() == POINT_LEN && p[0] == 4);
        let point = point.ok_or(PairError::PublicKey)?;
        let mut state = self.lock();
        let good = (state.code.as_ref())
            .is_some_and(|(h, made)| *h == hash(code) && fresh(*made, now_ms, CODE_LIFE_MS));
        if !good {
            return Err(PairError::Code);
        }
        let key = random_hex();
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(NAME_MAX)
            .collect();
        let phone = Phone {
            id: ulid::Ulid::generate().to_string(),
            name: name.trim().to_owned(),
            key_hash: hash(&key),
            public_key: hex(&point),
            paired_ms: now_ms,
            seen_ms: now_ms,
        };
        let id = phone.id.clone();
        let mut phones = state.phones.clone();
        phones.push(phone);
        self.save(&phones)
            .map_err(|e| PairError::Save(e.to_string()))?;
        state.phones = phones;
        state.code = None;
        Ok(Paired { id, key })
    }

    /// The device of `<id>.<key>`, marked as seen now.
    pub fn check(&self, bearer: &str, now_ms: u64) -> Option<Phone> {
        let (id, key) = bearer.split_once('.')?;
        let key_hash = hash(key);
        let mut state = self.lock();
        let phone = (state.phones.iter_mut()).find(|p| p.id == id && p.key_hash == key_hash)?;
        phone.seen_ms = now_ms;
        Some(phone.clone())
    }

    /// A number for the device to sign, good once.
    pub fn nonce(&self, phone: &str, now_ms: u64) -> String {
        let nonce = random_hex();
        let mut state = self.lock();
        (state.nonces).retain(|_, (_, made)| fresh(*made, now_ms, NONCE_LIFE_MS));
        if state.nonces.len() >= MOST_NONCES {
            state.nonces.clear();
        }
        (state.nonces).insert(nonce.clone(), (phone.to_owned(), now_ms));
        nonce
    }

    /// Whether `signature` (hex, ASN.1) is of this device over `nonce`, a line break and `body`.
    /// The number is spent whatever the answer.
    pub fn signed(
        &self,
        phone: &str,
        nonce: &str,
        body: &[u8],
        signature: &str,
        now_ms: u64,
    ) -> bool {
        let mut state = self.lock();
        let Some((whose, made)) = state.nonces.remove(nonce) else {
            return false;
        };
        if whose != phone || !fresh(made, now_ms, NONCE_LIFE_MS) {
            return false;
        }
        let Some(p) = state.phones.iter().find(|p| p.id == phone) else {
            return false;
        };
        good(&p.public_key, nonce, body, signature)
    }

    pub fn list(&self) -> Vec<Phone> {
        self.lock().phones.clone()
    }

    /// Takes the device's right away at once.
    pub fn remove(&self, id: &str) -> io::Result<()> {
        let mut state = self.lock();
        let mut phones = state.phones.clone();
        phones.retain(|p| p.id != id);
        self.save(&phones)?;
        state.phones = phones;
        state.nonces.retain(|_, (whose, _)| whose != id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    struct Device {
        pair: EcdsaKeyPair,
    }

    impl Device {
        fn new() -> Self {
            let rng = SystemRandom::new();
            let alg = &ECDSA_P256_SHA256_ASN1_SIGNING;
            let doc = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
            let pair = EcdsaKeyPair::from_pkcs8(alg, doc.as_ref(), &rng).unwrap();
            Self { pair }
        }

        fn public_key(&self) -> String {
            hex(self.pair.public_key().as_ref())
        }

        fn sign(&self, nonce: &str, body: &str) -> String {
            let said = format!("{nonce}\n{body}");
            let made = self.pair.sign(&SystemRandom::new(), said.as_bytes());
            hex(made.unwrap().as_ref())
        }
    }

    fn open() -> (tempfile::TempDir, Phones) {
        let dir = tempfile::tempdir().unwrap();
        let phones = Phones::open(dir.path()).unwrap();
        (dir, phones)
    }

    fn bearer(p: &Paired) -> String {
        format!("{}.{}", p.id, p.key)
    }

    #[test]
    fn a_code_pairs_one_device_within_five_minutes() {
        let (_dir, phones) = open();
        let d = Device::new();
        let code = phones.begin(1_000);
        let wrong = phones.pair("sai", "A", &d.public_key(), 1_000);
        assert_eq!(wrong, Err(PairError::Code));
        let late = phones.pair(&code, "A", &d.public_key(), 1_000 + CODE_LIFE_MS);
        assert_eq!(late, Err(PairError::Code));
        let bad = phones.pair(&code, "A", "04ff", 1_000);
        assert_eq!(bad, Err(PairError::PublicKey));
        phones.pair(&code, "A", &d.public_key(), 2_000).unwrap();
        let again = phones.pair(&code, "B", &d.public_key(), 2_000);
        assert_eq!(again, Err(PairError::Code));
        assert_eq!(phones.list().len(), 1);

        let first = phones.begin(3_000);
        phones.begin(3_000);
        let old = phones.pair(&first, "B", &d.public_key(), 3_000);
        assert_eq!(old, Err(PairError::Code));
    }

    #[test]
    fn a_device_is_known_by_its_key_until_it_is_removed() {
        let (dir, phones) = open();
        let code = phones.begin(0);
        let p = phones
            .pair(&code, " Máy\n của PO ", &Device::new().public_key(), 0)
            .unwrap();
        assert_eq!(
            phones.check(&bearer(&p), 9).unwrap().name,
            "Máy của PO",
            "no control characters in a name"
        );
        assert_eq!(phones.list()[0].seen_ms, 9);
        assert!(phones.check(&format!("{}.{}", p.id, "0"), 9).is_none());
        assert!(phones.check(&p.key, 9).is_none());

        let kept = fs::read_to_string(dir.path().join("dien-thoai.json")).unwrap();
        assert!(!kept.contains(&p.key), "the key is not written down");
        let later = Phones::open(dir.path()).unwrap();
        assert!(later.check(&bearer(&p), 9).is_some());

        let nonce = phones.nonce(&p.id, 9);
        phones.remove(&p.id).unwrap();
        assert!(phones.check(&bearer(&p), 9).is_none());
        assert!(!phones.signed(&p.id, &nonce, b"", "", 9));
        let later = Phones::open(dir.path()).unwrap();
        assert!(later.list().is_empty());
    }

    #[test]
    fn a_signature_is_good_once_for_one_body_and_one_device() {
        let (_dir, phones) = open();
        let d = Device::new();
        let pair = |d: &Device| {
            let code = phones.begin(0);
            phones.pair(&code, "A", &d.public_key(), 0).unwrap().id
        };
        let (me, other) = (pair(&d), pair(&Device::new()));
        let ok = |who: &str, nonce: &str, body: &str, sig: &str, now: u64| {
            phones.signed(who, nonce, body.as_bytes(), sig, now)
        };

        let n = phones.nonce(&me, 0);
        let sig = d.sign(&n, "gui");
        assert!(ok(&me, &n, "gui", &sig, 1));
        assert!(!ok(&me, &n, "gui", &sig, 1), "the number is spent");

        let n = phones.nonce(&me, 0);
        assert!(!ok(&me, &n, "khac", &d.sign(&n, "gui"), 1));
        let n = phones.nonce(&me, 0);
        assert!(!ok(&me, &n, "gui", &d.sign(&n, "gui"), NONCE_LIFE_MS));
        let n = phones.nonce(&other, 0);
        assert!(!ok(&me, &n, "gui", &d.sign(&n, "gui"), 1));
        let n = phones.nonce(&other, 0);
        assert!(!ok(&other, &n, "gui", &d.sign(&n, "gui"), 1));
        let n = phones.nonce(&me, 0);
        assert!(!ok(&me, &n, "gui", "không phải hex", 1));
    }

    /// Made by Java's `SHA256withECDSA`, as the Android app signs.
    #[test]
    fn a_signature_of_java_is_taken() {
        let point = "04984727498a58d6cc5fa7e3d5ca70fcdf108ad0971c88033a45d13d5ee2ca9e933981f7454ab4eca8a1ae9fe52d4683c0a87f0215f731e282c5bcd0e1ac93fea1";
        let signature = "30460221008ca62ccdc011decf9a8426b10343903c53d679545a7f7b4d5bb5fbc09a09234f022100bfdd11ecccc8e4bf981beaa34fd45060db482dfb9a9755dad8540003140f5d63";
        let body = "{\"viec\":\"gui\",\"chu\":\"Đơn\"}";
        assert!(good(point, "so", body.as_bytes(), signature));
        assert!(!good(point, "khac", body.as_bytes(), signature));
    }

    #[test]
    fn a_broken_file_is_not_taken_for_an_empty_one() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("dien-thoai.json"), "{hỏng").unwrap();
        assert!(Phones::open(dir.path()).is_err());
    }
}
