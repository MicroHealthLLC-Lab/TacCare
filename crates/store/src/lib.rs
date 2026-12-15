//! The encrypted store.
//!
//! Keys: a random vault key encrypts settings, the roster and one data key per casualty.
//! The vault key itself exists on disk only wrapped twice: by a key derived from the PIN,
//! and again by a key inside the phone's secure hardware. Destroying the hardware key
//! makes everything unreadable at once, which is what the emergency wipe does first.
pub mod crypto;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use crypto::Key;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use taccare_core::{Author, Body, Card, Event, Ms};

/// The phone's secure hardware, or a stand-in on a desktop.
pub trait Hardware: Send + Sync {
    fn seal(&self, data: &[u8]) -> Result<Vec<u8>, String>;
    fn open(&self, data: &[u8]) -> Result<Vec<u8>, String>;
    /// Destroy every key. Must be safe to call twice.
    fn destroy(&self);
}

/// A key in a file. For desktop development and tests only: it protects nothing from
/// someone who has the disk.
pub struct SoftHardware(pub PathBuf);
impl SoftHardware {
    fn key(&self) -> Result<Key, String> {
        if let Ok(b) = fs::read(&self.0) {
            return b.as_slice().try_into().map(|k: [u8; 32]| k.into()).map_err(|_| "bad key file".into());
        }
        let k = crypto::new_key();
        fs::write(&self.0, *k).map_err(|e| e.to_string())?;
        Ok(k)
    }
}
impl Hardware for SoftHardware {
    fn seal(&self, d: &[u8]) -> Result<Vec<u8>, String> {
        Ok(crypto::seal(&*self.key()?, "hw", d))
    }
    fn open(&self, d: &[u8]) -> Result<Vec<u8>, String> {
        crypto::open(&*self.key()?, "hw", d).map(|p| p.to_vec()).map_err(|_| "hardware key mismatch".into())
    }
    fn destroy(&self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Locked,
    NotSetUp,
    /// An earlier record was asked for while locked.
    Sealed,
    Missing,
    Damaged,
    Io(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Error::Locked => "Unlock to see this.",
            Error::NotSetUp => "TacCare is not set up yet.",
            Error::Sealed => "Unlock to open this record.",
            Error::Missing => "That record is not on this phone.",
            Error::Damaged => "This record could not be read.",
            Error::Io(e) => e,
        })
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Io(format!("Storage error: {e}"))
    }
}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(format!("Storage error: {e}"))
    }
}
impl From<crypto::Bad> for Error {
    fn from(_: crypto::Bad) -> Self {
        Error::Damaged
    }
}
pub type Res<T> = Result<T, Error>;

#[derive(Serialize, Deserialize)]
struct Vault {
    v: u8,
    salt: String,
    rounds: u32,
    pin: String,
    duress: Option<String>,
    public: String,
    private: String,
    fails: u32,
    wait_until: Ms,
    last_fail: Ms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum State {
    NotSetUp,
    Locked,
    Unlocked,
}

#[derive(Debug, PartialEq, Serialize)]
pub enum Unlock {
    Open,
    /// Tries left before a wait.
    Wrong { left: u32 },
    Wait { ms: i64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stub {
    pub id: String,
    pub number: u32,
    pub created: Ms,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Usage {
    pub total: u64,
    pub photos: u64,
    pub unsynced_entries: u64,
    pub unsynced_photos: u64,
    pub oldest_unsynced: Option<Ms>,
    pub offloaded: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhotoRow {
    pub id: String,
    pub casualty: String,
    pub created: Ms,
    pub sent: bool,
}

const FREE_TRIES: u32 = 5;
const WAITS: [i64; 4] = [60_000, 300_000, 900_000, 3_600_000];
const WIPE_MARK: &str = "wiping";

pub struct Store {
    dir: PathBuf,
    hw: Box<dyn Hardware>,
    db: Option<Connection>,
    key: Option<Key>,
    /// Data keys in use. When locked this only ever holds casualties started since locking.
    deks: HashMap<String, Key>,
    cache: HashMap<String, Vec<Event>>,
    pub rounds: u32,
}

fn b64(b: &[u8]) -> String {
    B64.encode(b)
}
fn unb64(s: &str) -> Res<Vec<u8>> {
    B64.decode(s).map_err(|_| Error::Damaged)
}

impl Store {
    pub fn open(dir: &Path, hw: Box<dyn Hardware>) -> Res<Store> {
        fs::create_dir_all(dir)?;
        let mut s = Store { dir: dir.into(), hw, db: None, key: None, deks: HashMap::new(), cache: HashMap::new(), rounds: 600_000 };
        if dir.join(WIPE_MARK).exists() {
            s.wipe();
        }
        s.connect()?;
        Ok(s)
    }

    fn connect(&mut self) -> Res<()> {
        fs::create_dir_all(self.dir.join("photos"))?;
        let db = Connection::open(self.dir.join("records.db"))?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA secure_delete=ON; PRAGMA temp_store=MEMORY;
             CREATE TABLE IF NOT EXISTS casualty(id TEXT PRIMARY KEY, number INTEGER NOT NULL, created INTEGER NOT NULL, dek BLOB, boxed INTEGER NOT NULL DEFAULT 0, verified INTEGER NOT NULL DEFAULT 0, offloaded INTEGER NOT NULL DEFAULT 0, synced_at INTEGER);
             CREATE TABLE IF NOT EXISTS event(seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT UNIQUE NOT NULL, casualty TEXT NOT NULL, data BLOB NOT NULL, sent INTEGER NOT NULL DEFAULT 0);
             CREATE INDEX IF NOT EXISTS event_casualty ON event(casualty, seq);
             CREATE TABLE IF NOT EXISTS photo(id TEXT PRIMARY KEY, casualty TEXT NOT NULL, created INTEGER NOT NULL, bytes INTEGER NOT NULL, full INTEGER NOT NULL DEFAULT 1, thumb BLOB, sent INTEGER NOT NULL DEFAULT 0);
             CREATE TABLE IF NOT EXISTS secret(k TEXT PRIMARY KEY, v BLOB NOT NULL);
             CREATE TABLE IF NOT EXISTS plain(k TEXT PRIMARY KEY, v TEXT NOT NULL);",
        )?;
        self.db = Some(db);
        Ok(())
    }

    fn db(&self) -> Res<&Connection> {
        self.db.as_ref().ok_or(Error::NotSetUp)
    }
    fn vk(&self) -> Res<&Key> {
        self.key.as_ref().ok_or(Error::Locked)
    }
    fn vault_path(&self) -> PathBuf {
        self.dir.join("vault.json")
    }
    fn vault(&self) -> Res<Vault> {
        let b = fs::read(self.vault_path()).map_err(|_| Error::NotSetUp)?;
        serde_json::from_slice(&b).map_err(|_| Error::Damaged)
    }
    /// Replace the file in one step, so a crash leaves the old one or the new one.
    fn save_vault(&self, v: &Vault) -> Res<()> {
        let tmp = self.dir.join("vault.tmp");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec(v).map_err(|_| Error::Damaged)?)?;
        f.sync_all()?;
        fs::rename(tmp, self.vault_path())?;
        Ok(())
    }

    pub fn state(&self) -> State {
        if self.key.is_some() {
            State::Unlocked
        } else if self.vault_path().exists() {
            State::Locked
        } else {
            State::NotSetUp
        }
    }

    pub fn setup(&mut self, pin: &str, duress: Option<&str>) -> Res<()> {
        if self.state() != State::NotSetUp {
            return Err(Error::Io("TacCare is already set up.".into()));
        }
        let vk = crypto::new_key();
        let (private, public) = crypto::box_keys();
        let v = self.wrap(pin, duress, &vk, b64(&public), b64(&crypto::seal(&vk, "box", &private)))?;
        self.save_vault(&v)?;
        self.key = Some(vk);
        Ok(())
    }

    fn wrap(&self, pin: &str, duress: Option<&str>, vk: &Key, public: String, private: String) -> Res<Vault> {
        let salt: [u8; 16] = crypto::random();
        let kek = crypto::pin_key(pin, &salt, self.rounds);
        let pin_wrap = self.hw.seal(&crypto::seal(&kek, "pin", &**vk)).map_err(Error::Io)?;
        // The duress mark is a random value sealed by the duress PIN. It also sits inside
        // a hardware wrap, so the file alone does not reveal either PIN.
        let duress = match duress.filter(|d| *d != pin) {
            Some(d) => Some(b64(&self.hw.seal(&crypto::seal(&crypto::pin_key(d, &salt, self.rounds), "duress", &crypto::random::<32>())).map_err(Error::Io)?)),
            None => None,
        };
        Ok(Vault { v: 1, salt: b64(&salt), rounds: self.rounds, pin: b64(&pin_wrap), duress, public, private, fails: 0, wait_until: 0, last_fail: 0 })
    }

    /// Change the PINs. Needs an unlocked store.
    pub fn set_pins(&mut self, pin: &str, duress: Option<&str>) -> Res<()> {
        let old = self.vault()?;
        let v = self.wrap(pin, duress, self.vk()?, old.public, old.private)?;
        self.save_vault(&v)
    }

    /// Wrong PINs slow down reading and never destroy it: a lost record costs more than a
    /// slow attacker gains, and the hardware wrap stops guessing anywhere but on this phone.
    pub fn unlock_pin(&mut self, pin: &str, now: Ms) -> Res<Unlock> {
        let mut v = self.vault()?;
        // A clock moved backwards does not end a wait early.
        let wait = v.wait_until - now.max(v.last_fail);
        if wait > 0 {
            return Ok(Unlock::Wait { ms: wait });
        }
        let kek = crypto::pin_key(pin, &unb64(&v.salt)?, v.rounds);
        let inner = self.hw.open(&unb64(&v.pin)?).map_err(Error::Io)?;
        if let Ok(vk) = crypto::open_key(&kek, "pin", &inner) {
            if v.fails > 0 {
                (v.fails, v.wait_until, v.last_fail) = (0, 0, 0);
                self.save_vault(&v)?;
            }
            self.accept(vk)?;
            return Ok(Unlock::Open);
        }
        if let Some(d) = &v.duress {
            let inner = self.hw.open(&unb64(d)?).map_err(Error::Io)?;
            if crypto::open(&kek, "duress", &inner).is_ok() {
                self.wipe();
                self.connect()?;
                self.setup(pin, None)?;
                return Ok(Unlock::Open);
            }
        }
        v.fails += 1;
        v.last_fail = now.max(v.last_fail);
        let over = v.fails.saturating_sub(FREE_TRIES - 1) as usize;
        if over > 0 {
            v.wait_until = v.last_fail + WAITS[(over - 1).min(WAITS.len() - 1)];
        }
        self.save_vault(&v)?;
        Ok(if over > 0 { Unlock::Wait { ms: v.wait_until - v.last_fail } } else { Unlock::Wrong { left: FREE_TRIES - v.fails } })
    }

    /// The vault key, for the biometric key in secure hardware to wrap.
    pub fn export_key(&self) -> Res<Key> {
        self.vk().cloned()
    }

    pub fn unlock_key(&mut self, key: &[u8]) -> Res<()> {
        let vk: Key = <[u8; 32]>::try_from(key).map_err(|_| Error::Damaged)?.into();
        let v = self.vault()?;
        // Prove it is the right key before trusting it.
        crypto::open(&vk, "box", &unb64(&v.private)?)?;
        self.accept(vk)
    }

    /// Take over the data keys of anything recorded while locked.
    fn accept(&mut self, vk: Key) -> Res<()> {
        let v = self.vault()?;
        let private = crypto::open(&vk, "box", &unb64(&v.private)?)?;
        let db = self.db()?;
        let boxed: Vec<(String, Vec<u8>)> = db.prepare("SELECT id, dek FROM casualty WHERE boxed=1 AND dek IS NOT NULL")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        for (id, d) in boxed {
            // One damaged record must not block access to the others.
            if let Ok(k) = crypto::box_open(&private, &id, &d) {
                db.execute("UPDATE casualty SET dek=?2, boxed=0 WHERE id=?1", params![id, crypto::seal(&vk, &id, &k)])?;
            }
        }
        self.key = Some(vk);
        self.deks.clear();
        self.cache.clear();
        Ok(())
    }

    pub fn lock(&mut self) {
        self.key = None;
        self.deks.clear();
        self.cache.clear();
    }

    /// Forget casualties started while locked, so even those can no longer be read.
    pub fn seal_capture(&mut self) {
        if self.key.is_none() {
            self.deks.clear();
            self.cache.clear();
        }
    }

    // ---- casualties and entries ----

    /// Works in any state after setup, including locked.
    pub fn new_casualty(&mut self, now: Ms, author: &Author, device: &str) -> Res<String> {
        let id = uuid::Uuid::new_v4().to_string();
        let number: u32 = self.db()?.query_row("SELECT COALESCE(MAX(number),0)+1 FROM casualty", [], |r| r.get(0))?;
        self.add_casualty(&id, number, now)?;
        let e = Event { id: uuid::Uuid::new_v4().to_string(), casualty: id.clone(), at: now, recorded: now, author: author.clone(), device: device.into(), method: taccare_core::Method::Tap, confirmed: true, check: None, body: Body::Created { number } };
        self.append(&[e], false)?;
        Ok(id)
    }

    fn add_casualty(&mut self, id: &str, number: u32, created: Ms) -> Res<()> {
        let dek = crypto::new_key();
        let (wrapped, boxed) = match &self.key {
            Some(vk) => (crypto::seal(vk, id, &*dek), 0),
            None => (crypto::box_seal(&unb64(&self.vault()?.public)?, id, &*dek)?, 1),
        };
        self.db()?.execute("INSERT INTO casualty(id, number, created, dek, boxed) VALUES(?1,?2,?3,?4,?5)", params![id, number, created, wrapped, boxed])?;
        self.deks.insert(id.into(), dek);
        self.cache.insert(id.into(), Vec::new());
        Ok(())
    }

    /// Bring in a casualty from a handoff or a server. Entries already here are skipped.
    /// Returns how many were new.
    pub fn merge(&mut self, events: &[Event], on_server: bool) -> Res<usize> {
        let Some(first) = events.first() else { return Ok(0) };
        let id = first.casualty.clone();
        if events.iter().any(|e| e.casualty != id) {
            return Err(Error::Damaged);
        }
        let row: Option<(u32, bool)> = self.db()?.query_row("SELECT offloaded, dek IS NOT NULL FROM casualty WHERE id=?1", [&id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match row {
            Some((_, true)) => {}
            found => {
                self.vk()?;
                let number: u32 = match found {
                    Some(_) => {
                        let n = self.db()?.query_row("SELECT number FROM casualty WHERE id=?1", [&id], |r| r.get(0))?;
                        self.db()?.execute("DELETE FROM casualty WHERE id=?1", [&id])?;
                        n
                    }
                    None => self.db()?.query_row("SELECT COALESCE(MAX(number),0)+1 FROM casualty", [], |r| r.get(0))?,
                };
                let created = events.iter().map(|e| e.at).filter(|t| *t > 0).min().unwrap_or(first.recorded);
                self.add_casualty(&id, number, created)?;
            }
        }
        self.append(events, on_server)
    }

    fn dek(&mut self, casualty: &str) -> Res<Key> {
        if let Some(k) = self.deks.get(casualty) {
            return Ok(k.clone());
        }
        let vk = self.key.as_ref().ok_or(Error::Sealed)?;
        let d: Option<Option<Vec<u8>>> = self.db()?.query_row("SELECT dek FROM casualty WHERE id=?1", [casualty], |r| r.get(0)).optional()?;
        let k = crypto::open_key(vk, casualty, &d.flatten().ok_or(Error::Missing)?)?;
        self.deks.insert(casualty.into(), k.clone());
        Ok(k)
    }

    /// Save entries. They are on disk when this returns.
    pub fn append(&mut self, events: &[Event], on_server: bool) -> Res<usize> {
        let mut keys = Vec::new();
        for e in events {
            keys.push(self.dek(&e.casualty)?);
            self.events(&e.casualty)?;
        }
        let db = self.db.as_mut().ok_or(Error::NotSetUp)?;
        let tx = db.transaction()?;
        let mut fresh = Vec::new();
        for (e, k) in events.iter().zip(&keys) {
            let blob = crypto::seal(k, &e.id, &serde_json::to_vec(e).map_err(|_| Error::Damaged)?);
            let n = tx.execute("INSERT OR IGNORE INTO event(id, casualty, data, sent) VALUES(?1,?2,?3,?4)", params![e.id, e.casualty, blob, on_server as i32])?;
            if n == 1 {
                // What came from the server was already marked there by whoever sent it.
                if let (false, Body::Void { target } | Body::Confirm { target }) = (on_server, &e.body) {
                    tx.execute("UPDATE event SET sent=2 WHERE id=?1 AND sent=1", [target])?;
                }
                fresh.push(e.clone());
            }
        }
        tx.commit()?;
        let n = fresh.len();
        for e in fresh {
            self.cache.entry(e.casualty.clone()).or_default().push(e);
        }
        Ok(n)
    }

    pub fn events(&mut self, casualty: &str) -> Res<Vec<Event>> {
        if let Some(v) = self.cache.get(casualty) {
            return Ok(v.clone());
        }
        let k = self.dek(casualty)?;
        let rows: Vec<(String, Vec<u8>)> = self.db()?.prepare("SELECT id, data FROM event WHERE casualty=?1 ORDER BY seq")?.query_map([casualty], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let v: Vec<Event> = rows.iter().filter_map(|(id, d)| serde_json::from_slice(&crypto::open(&k, id, d).ok()?).ok()).collect();
        self.cache.insert(casualty.into(), v.clone());
        Ok(v)
    }

    /// Readable casualties, newest first. Locked, this is only what was started since.
    pub fn cards(&mut self) -> Res<Vec<Card>> {
        let ids: Vec<String> = if self.key.is_some() { self.db()?.prepare("SELECT id FROM casualty WHERE dek IS NOT NULL ORDER BY number DESC")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()? } else { self.deks.keys().cloned().collect() };
        let mut out: Vec<Card> = Vec::new();
        for id in ids {
            match self.events(&id) {
                Ok(e) if !e.is_empty() => {
                    let mut c = Card::build(&e);
                    // Numbers are this phone's own: two phones may both have a C1.
                    c.number = self.db()?.query_row("SELECT number FROM casualty WHERE id=?1", [&id], |r| r.get(0))?;
                    out.push(c);
                }
                _ => {}
            }
        }
        out.sort_by_key(|c| std::cmp::Reverse(c.number));
        Ok(out)
    }

    pub fn stubs(&self) -> Res<Vec<Stub>> {
        self.vk()?;
        Ok(self.db()?.prepare("SELECT id, number, created FROM casualty WHERE offloaded=1 ORDER BY number DESC")?.query_map([], |r| Ok(Stub { id: r.get(0)?, number: r.get(1)?, created: r.get(2)? }))?.collect::<Result<_, _>>()?)
    }

    // ---- photos ----

    fn photo_path(&self, id: &str) -> Res<PathBuf> {
        if id.len() > 64 || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
            return Err(Error::Missing);
        }
        Ok(self.dir.join("photos").join(format!("{id}.bin")))
    }

    pub fn add_photo(&mut self, casualty: &str, id: &str, now: Ms, jpeg: &[u8], thumb: &[u8]) -> Res<()> {
        let k = self.dek(casualty)?;
        let path = self.photo_path(id)?;
        let sealed = crypto::seal(&k, id, jpeg);
        let mut f = fs::File::create(&path)?;
        f.write_all(&sealed)?;
        f.sync_all()?;
        self.db()?.execute("INSERT OR REPLACE INTO photo(id, casualty, created, bytes, thumb) VALUES(?1,?2,?3,?4,?5)", params![id, casualty, now, sealed.len() as i64, (!thumb.is_empty()).then(|| crypto::seal(&k, &format!("{id}.t"), thumb))])?;
        Ok(())
    }

    pub fn photo(&mut self, id: &str, thumb: bool) -> Res<Vec<u8>> {
        let (c, t): (String, Option<Vec<u8>>) = self.db()?.query_row("SELECT casualty, thumb FROM photo WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or(Error::Missing)?;
        let k = self.dek(&c)?;
        // A photo brought back from a server has no small copy. The full one stands in.
        let out = if let (true, Some(t)) = (thumb, t) { crypto::open(&k, &format!("{id}.t"), &t)? } else { crypto::open(&k, id, &fs::read(self.photo_path(id)?).map_err(|_| Error::Missing)?)? };
        Ok(out.to_vec())
    }

    // ---- settings ----

    /// Encrypted setting: profile, roster, server sign-in.
    pub fn put<T: Serialize>(&self, k: &str, v: &T) -> Res<()> {
        let d = crypto::seal(self.vk()?, k, &serde_json::to_vec(v).map_err(|_| Error::Damaged)?);
        self.db()?.execute("INSERT OR REPLACE INTO secret(k,v) VALUES(?1,?2)", params![k, d])?;
        Ok(())
    }
    pub fn get<T: DeserializeOwned>(&self, k: &str) -> Res<Option<T>> {
        let d: Option<Vec<u8>> = self.db()?.query_row("SELECT v FROM secret WHERE k=?1", [k], |r| r.get(0)).optional()?;
        match d {
            None => Ok(None),
            Some(d) => Ok(serde_json::from_slice(&crypto::open(self.vk()?, k, &d)?).ok()),
        }
    }
    /// Readable while locked. Never put anything about a person here.
    pub fn put_plain<T: Serialize>(&self, k: &str, v: &T) -> Res<()> {
        self.db()?.execute("INSERT OR REPLACE INTO plain(k,v) VALUES(?1,?2)", params![k, serde_json::to_string(v).map_err(|_| Error::Damaged)?])?;
        Ok(())
    }
    pub fn get_plain<T: DeserializeOwned>(&self, k: &str) -> Option<T> {
        let s: String = self.db().ok()?.query_row("SELECT v FROM plain WHERE k=?1", [k], |r| r.get(0)).ok()?;
        serde_json::from_str(&s).ok()
    }

    // ---- sync bookkeeping ----

    /// Casualties with something to send, oldest first.
    pub fn pending(&self) -> Res<Vec<String>> {
        self.vk()?;
        Ok(self.db()?.prepare("SELECT c.id FROM casualty c WHERE EXISTS(SELECT 1 FROM event e WHERE e.casualty=c.id AND e.sent<>1) ORDER BY c.number")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }
    /// (never sent, sent but since changed)
    pub fn unsent(&self, casualty: &str) -> Res<(Vec<String>, Vec<String>)> {
        let rows: Vec<(String, i32)> = self.db()?.prepare("SELECT id, sent FROM event WHERE casualty=?1 AND sent<>1 ORDER BY seq")?.query_map([casualty], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let (a, b): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(_, s)| *s == 0);
        Ok((a.into_iter().map(|x| x.0).collect(), b.into_iter().map(|x| x.0).collect()))
    }
    pub fn mark_sent(&mut self, ids: &[String]) -> Res<()> {
        let tx = self.db.as_mut().ok_or(Error::NotSetUp)?.transaction()?;
        for i in ids {
            tx.execute("UPDATE event SET sent=1 WHERE id=?1", [i])?;
        }
        tx.commit()?;
        Ok(())
    }
    /// The server copy was read back and matched this many entries.
    pub fn mark_verified(&self, casualty: &str, entries: usize, now: Ms) -> Res<()> {
        self.db()?.execute("UPDATE casualty SET verified=?2, synced_at=?3 WHERE id=?1", params![casualty, entries as i64, now])?;
        Ok(())
    }
    pub fn unsent_photos(&self) -> Res<Vec<PhotoRow>> {
        Ok(self.db()?.prepare("SELECT id, casualty, created, sent FROM photo WHERE sent=0 AND full=1 ORDER BY created")?.query_map([], |r| Ok(PhotoRow { id: r.get(0)?, casualty: r.get(1)?, created: r.get(2)?, sent: r.get(3)? }))?.collect::<Result<_, _>>()?)
    }
    pub fn mark_photo_sent(&self, id: &str) -> Res<()> {
        self.db()?.execute("UPDATE photo SET sent=1 WHERE id=?1", [id])?;
        Ok(())
    }

    // ---- storage ----

    pub fn usage(&self) -> Res<Usage> {
        let db = self.db()?;
        let n = |q: &str| -> Res<u64> { Ok(db.query_row(q, [], |r| r.get::<_, Option<i64>>(0))?.unwrap_or(0) as u64) };
        let photos = n("SELECT SUM(bytes) FROM photo WHERE full=1")? + n("SELECT SUM(LENGTH(thumb)) FROM photo")?;
        Ok(Usage {
            photos,
            total: photos + n("SELECT SUM(LENGTH(data)) FROM event")?,
            unsynced_entries: n("SELECT COUNT(*) FROM event WHERE sent<>1")?,
            unsynced_photos: n("SELECT COUNT(*) FROM photo WHERE sent=0 AND full=1")?,
            oldest_unsynced: db.query_row("SELECT MIN(c.created) FROM casualty c JOIN event e ON e.casualty=c.id WHERE e.sent<>1", [], |r| r.get(0))?,
            offloaded: n("SELECT COUNT(*) FROM casualty WHERE offloaded=1")?,
        })
    }

    /// Remove what the server has proven it holds, oldest first, until usage is at 80% of
    /// `limit`. Nothing unsent is ever touched. `all` ignores the limit.
    pub fn offload(&mut self, limit: u64, all: bool) -> Res<u64> {
        self.vk()?;
        let before = self.usage()?.total;
        if !all && before <= limit {
            return Ok(0);
        }
        let goal = if all { 0 } else { limit / 10 * 8 };
        let closed = self.proven(Ms::MAX)?;
        for pass in 0..3 {
            for id in &closed {
                if self.usage()?.total <= goal {
                    return Ok(before - self.usage()?.total);
                }
                match pass {
                    0 => self.drop_photo_files(id)?,
                    1 => {
                        self.db()?.execute("UPDATE photo SET thumb=NULL WHERE casualty=?1", [id])?;
                    }
                    _ => self.remove_body(id)?,
                }
            }
        }
        Ok(before - self.usage()?.total)
    }

    /// Remove closed cards that the server was proven to hold before `cutoff`. Returns how many.
    pub fn offload_older(&mut self, cutoff: Ms) -> Res<usize> {
        self.vk()?;
        let ids = self.proven(cutoff)?;
        for id in &ids {
            self.drop_photo_files(id)?;
            self.remove_body(id)?;
        }
        Ok(ids.len())
    }

    /// Closed casualties with nothing unsent, read back whole from the server before `cutoff`.
    /// Oldest first. Only these may be removed.
    fn proven(&mut self, cutoff: Ms) -> Res<Vec<String>> {
        let ids: Vec<String> = self
            .db()?
            .prepare(
                "SELECT c.id FROM casualty c WHERE c.offloaded=0 AND c.verified>0 AND c.synced_at<?1 AND c.verified=(SELECT COUNT(*) FROM event e WHERE e.casualty=c.id)
                 AND NOT EXISTS(SELECT 1 FROM event e WHERE e.casualty=c.id AND e.sent<>1) AND NOT EXISTS(SELECT 1 FROM photo p WHERE p.casualty=c.id AND p.sent=0) ORDER BY c.created",
            )?
            .query_map([cutoff], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let mut closed = Vec::new();
        for id in ids {
            if Card::build(&self.events(&id)?).closed {
                closed.push(id);
            }
        }
        Ok(closed)
    }

    fn remove_body(&mut self, id: &str) -> Res<()> {
        let db = self.db()?;
        db.execute("UPDATE casualty SET dek=NULL, offloaded=1 WHERE id=?1", [id])?;
        db.execute("DELETE FROM event WHERE casualty=?1", [id])?;
        db.execute("DELETE FROM photo WHERE casualty=?1", [id])?;
        self.deks.remove(id);
        self.cache.remove(id);
        Ok(())
    }

    fn drop_photo_files(&self, casualty: &str) -> Res<()> {
        let ids: Vec<String> = self.db()?.prepare("SELECT id FROM photo WHERE casualty=?1 AND full=1")?.query_map([casualty], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for p in ids {
            let _ = fs::remove_file(self.photo_path(&p)?);
            self.db()?.execute("UPDATE photo SET full=0 WHERE id=?1", [&p])?;
        }
        Ok(())
    }

    /// Emergency wipe. Keys first, so everything is unreadable at once; files after. Never
    /// fails, never waits, never touches the network. If the phone dies part way, the mark
    /// makes the next launch finish the job.
    pub fn wipe(&mut self) {
        let _ = fs::write(self.dir.join(WIPE_MARK), b"1");
        self.hw.destroy();
        let _ = fs::remove_file(self.vault_path());
        self.lock();
        self.db = None;
        let mark = self.dir.join(WIPE_MARK);
        let mut clean = true;
        for e in fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p == mark {
                continue;
            }
            clean &= if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) }.is_ok();
        }
        if clean {
            let _ = fs::remove_file(mark);
        }
    }

    /// After a wipe: an empty store ready for setup.
    pub fn reset(&mut self) -> Res<()> {
        self.connect()
    }
}
