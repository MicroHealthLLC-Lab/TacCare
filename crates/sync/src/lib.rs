//! FHIR sync. The store is locked only for the moments it is read or written, never while
//! waiting on a radio, so recording is never held up by the network.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;
use taccare_core::api::{Server, SyncReport};
use taccare_core::fhir::{self, Ctx, SYS};
use taccare_core::{Body, Event, Identity, Ms};
use taccare_store::Store;

#[derive(Debug)]
pub enum Fail {
    /// No answer. Try again later.
    Offline,
    /// The server answered and refused, in words for the user.
    Refused(String),
    Store(String),
    /// Radio silence was turned on, or the vault was locked.
    Stopped,
}
type Res<T> = Result<T, Fail>;

impl Fail {
    pub fn words(&self) -> String {
        match self {
            Fail::Offline => "No answer from the server. Everything is still on this phone and will be sent later.".into(),
            Fail::Refused(m) => m.clone(),
            Fail::Store(m) => m.clone(),
            Fail::Stopped => "Sync stopped. Everything not yet sent is still on this phone.".into(),
        }
    }
}
impl From<taccare_store::Error> for Fail {
    fn from(e: taccare_store::Error) -> Self {
        Fail::Store(e.to_string())
    }
}

pub const SIMPLR_NOTE: &str = "SimplR EHR cannot link these entries to the patient yet, so nothing was sent. Everything is still on this phone. See docs/SIMPLR.md.";
/// Entries in one request. Small enough to get through a short contact window.
const BATCH: usize = 25;

pub struct Client {
    http: ureq::Agent,
    base: String,
    bearer: Option<String>,
    transaction: bool,
    /// Empty when the server did not say.
    types: HashSet<String>,
    pub software: String,
}

fn safe_url(u: &str) -> Res<String> {
    let u = u.trim().trim_end_matches('/').to_string();
    let host = u.strip_prefix("http://").map(|r| r.split(['/', ':']).next().unwrap_or("").to_string());
    match host {
        None if u.starts_with("https://") => Ok(u),
        Some(h) if h == "localhost" || h == "127.0.0.1" => Ok(u),
        _ => Err(Fail::Refused("The server address must start with https://".into())),
    }
}

/// A certificate problem is not a signal problem, and the user must be told which it is.
fn unreachable(e: ureq::Error) -> Fail {
    let tls = match &e {
        ureq::Error::Rustls(_) | ureq::Error::Tls(_) => true,
        ureq::Error::Io(i) => i.get_ref().is_some_and(|s| s.is::<rustls::Error>()),
        _ => false,
    };
    if tls { Fail::Refused("The server's security certificate is not trusted. Nothing was sent. If your network has its own certificate authority, add it in Settings, Sync.".into()) } else { Fail::Offline }
}

/// The certificates in PEM text. A private key or anything else in the file is ignored.
pub fn authorities(pem: &str) -> Res<Vec<ureq::tls::Certificate<'static>>> {
    let v: Vec<_> = ureq::tls::parse_pem(pem.as_bytes()).filter_map(|i| match i { Ok(ureq::tls::PemItem::Certificate(c)) => Some(c), _ => None }).collect();
    if v.is_empty() { Err(Fail::Refused("No certificate was found in that file. TacCare reads PEM files (.pem, .crt, .cer).".into())) } else { Ok(v) }
}

impl Client {
    pub fn connect(s: &Server) -> Res<Client> {
        if s.url.trim().is_empty() {
            return Err(Fail::Refused("No server is set up.".into()));
        }
        let mut tls = ureq::tls::TlsConfig::builder();
        if !s.ca.trim().is_empty() {
            tls = tls.root_certs(ureq::tls::RootCerts::Specific(std::sync::Arc::new(authorities(&s.ca)?)));
        }
        let http: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls.build())
            .http_status_as_error(false)
            .max_redirects(0) // a redirect could carry the record to another host
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(60)))
            .user_agent("TacCare")
            .build()
            .into();
        let mut c = Client { http, base: safe_url(&s.url)?, bearer: None, transaction: true, types: HashSet::new(), software: String::new() };
        match s.auth.as_str() {
            "token" => c.bearer = Some(s.token.trim().to_string()),
            "client" => c.bearer = Some(c.sign_in(s)?),
            _ => {}
        }
        let (code, caps) = c.call("GET", "metadata", None)?;
        if code != 200 || caps["resourceType"] != "CapabilityStatement" {
            return Err(refused(code, &caps, "That address is not a FHIR server."));
        }
        if !caps["fhirVersion"].as_str().unwrap_or("").starts_with("4.") {
            return Err(Fail::Refused(format!("That server speaks FHIR {}. TacCare needs FHIR R4.", caps["fhirVersion"].as_str().unwrap_or("of an unknown version"))));
        }
        let rest = &caps["rest"][0];
        let has = |v: &Value, want: &str| v.as_array().is_some_and(|a| a.iter().any(|i| i["code"] == want));
        c.transaction = has(&rest["interaction"], "transaction");
        c.types = rest["resource"].as_array().into_iter().flatten().filter(|r| has(&r["interaction"], "create") || has(&r["interaction"], "update")).filter_map(|r| r["type"].as_str().map(str::to_string)).collect();
        c.software = caps["software"]["name"].as_str().unwrap_or("FHIR server").to_string();
        Ok(c)
    }

    fn sign_in(&self, s: &Server) -> Res<String> {
        let mut at = s.token_url.trim().to_string();
        if at.is_empty() {
            at = self.call("GET", ".well-known/smart-configuration", None)?.1["token_endpoint"].as_str().unwrap_or("").to_string();
            if at.is_empty() {
                return Err(Fail::Refused("The server did not say where to sign in. Enter the token address in Settings.".into()));
            }
        }
        let mut r = self
            .http
            .post(&safe_url(&at)?)
            .send_form([("grant_type", "client_credentials"), ("client_id", s.client_id.trim()), ("client_secret", s.client_secret.trim())])
            .map_err(unreachable)?;
        let v: Value = r.body_mut().read_json().unwrap_or_default();
        v["access_token"].as_str().map(str::to_string).ok_or_else(|| Fail::Refused("The server did not accept this app's sign-in. Check the client ID and secret.".into()))
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Res<(u16, Value)> {
        let url = if path.is_empty() { self.base.clone() } else if path.starts_with(&self.base) { path.to_string() } else { format!("{}/{path}", self.base) };
        let mut b = ureq::http::Request::builder().method(method).uri(&url).header("Accept", "application/fhir+json").header("Prefer", "return=minimal")
            // Servers may answer a repeated search from memory. Proof that something arrived
            // has to be fresh.
            .header("Cache-Control", "no-cache");
        if let Some(t) = &self.bearer {
            b = b.header("Authorization", format!("Bearer {t}"));
        }
        let bad = |_| Fail::Refused("The server address is not valid.".into());
        let sent = match body {
            Some(v) => self.http.run(b.header("Content-Type", "application/fhir+json").body(v.to_string()).map_err(bad)?),
            None => self.http.run(b.body(()).map_err(bad)?),
        };
        let mut r = sent.map_err(unreachable)?;
        let code = r.status().as_u16();
        let location = r.headers().get("location").and_then(|l| l.to_str().ok()).map(str::to_string);
        let text = r.body_mut().with_config().limit(64 << 20).read_to_string().map_err(|_| Fail::Offline)?;
        let mut v: Value = serde_json::from_str(&text).unwrap_or_default();
        if let (true, Some(l)) = (v.is_null(), location) {
            v = json!({ "location": l });
        }
        Ok((code, v))
    }

    /// "Type/id" of the resource TacCare made with this identifier.
    fn find(&self, kind: &str, id: &str) -> Res<Option<String>> {
        let (code, v) = self.call("GET", &format!("{kind}?identifier={}&_elements=id", enc(&format!("{SYS}|{id}"))), None)?;
        if code >= 400 {
            return Err(refused(code, &v, "The server would not search."));
        }
        Ok(v["entry"][0]["resource"]["id"].as_str().map(|i| format!("{kind}/{i}")))
    }

    /// A search sent as a form, so that names and numbers stay out of web addresses and the
    /// logs that record them.
    fn search(&self, kind: &str, form: &[(&str, String)]) -> Res<Vec<Value>> {
        let mut b = self.http.post(&format!("{}/{kind}/_search", self.base)).header("Accept", "application/fhir+json").header("Cache-Control", "no-cache");
        if let Some(t) = &self.bearer {
            b = b.header("Authorization", format!("Bearer {t}"));
        }
        let mut r = b.send_form(form.iter().map(|(k, v)| (*k, v.as_str()))).map_err(unreachable)?;
        let code = r.status().as_u16();
        let v: Value = r.body_mut().with_config().limit(16 << 20).read_json().unwrap_or_default();
        if code >= 400 {
            return Err(refused(code, &v, "The server would not search."));
        }
        Ok(v["entry"].as_array().into_iter().flatten().map(|e| e["resource"].clone()).collect())
    }

    /// Returns what the server would not take, in plain words.
    fn send(&self, bundle: &Value) -> Res<Vec<String>> {
        let fits = self.types.is_empty() || bundle["entry"].as_array().into_iter().flatten().all(|e| self.types.contains(e["resource"]["resourceType"].as_str().unwrap_or("")));
        if self.transaction && fits {
            let (code, v) = self.call("POST", "", Some(bundle))?;
            let good = |v: &Value| v["entry"].as_array().is_some_and(|a| a.len() == bundle["entry"].as_array().map_or(0, Vec::len) && a.iter().all(|e| e["response"]["status"].as_str().is_some_and(|s| s.starts_with('2'))));
            if code < 300 && good(&v) {
                return Ok(vec![]);
            }
            if matches!(code, 401 | 403 | 429) || code >= 500 {
                return Err(refused(code, &v, "The server refused the record."));
            }
            // Anything else: the server does not like something in the bundle. Go one by one
            // so that one bad entry cannot hold up the rest.
        }
        self.send_singly(bundle)
    }

    fn send_singly(&self, bundle: &Value) -> Res<Vec<String>> {
        let mut at: HashMap<String, String> = HashMap::new();
        let mut kept = Vec::new();
        for e in bundle["entry"].as_array().into_iter().flatten() {
            let kind = e["resource"]["resourceType"].as_str().unwrap_or("");
            if !self.types.is_empty() && !self.types.contains(kind) {
                kept.push(format!("This server does not take {}.", plain(kind)));
                continue;
            }
            let mut text = e["resource"].to_string();
            for (urn, real) in &at {
                text = text.replace(urn.as_str(), real);
            }
            if text.contains("urn:uuid:") {
                // Never send an entry that has lost its patient.
                kept.push(format!("Could not attach {} to the patient on the server.", plain(kind)));
                continue;
            }
            let mut res: Value = serde_json::from_str(&text).unwrap_or_default();
            let full = e["fullUrl"].as_str().unwrap_or("").to_string();
            let own = e["resource"]["id"].as_str();
            let there = match own {
                Some(id) => Some(format!("{kind}/{id}")),
                None => self.find(kind, res["identifier"]["value"].as_str().or(res["identifier"][0]["value"].as_str()).unwrap_or(""))?,
            };
            let put = e["request"]["method"] == "PUT";
            let (code, v) = match &there {
                Some(p) if !put => {
                    at.insert(full, p.clone());
                    continue;
                }
                Some(p) => {
                    res["id"] = json!(p.split('/').nth(1));
                    self.call("PUT", p, Some(&res))?
                }
                None => self.call("POST", kind, Some(&res))?,
            };
            if matches!(code, 401 | 403 | 429) || code >= 500 {
                return Err(refused(code, &v, "The server refused the record."));
            }
            if code >= 300 {
                kept.push(format!("The server refused {}: {}", plain(kind), reason(&v)));
                continue;
            }
            let real = there.or_else(|| v["id"].as_str().map(|i| format!("{kind}/{i}"))).or_else(|| {
                let l = v["location"].as_str()?;
                let mut p = l.split('/').skip_while(|s| *s != kind).skip(1);
                Some(format!("{kind}/{}", p.next()?))
            });
            if let Some(r) = real {
                at.insert(full, r);
            }
        }
        kept.sort();
        kept.dedup();
        Ok(kept)
    }

    fn attachment(&self, doc: &Value) -> Res<Option<String>> {
        let a = &doc["content"][0]["attachment"];
        if let Some(d) = a["data"].as_str() {
            return Ok(Some(d.to_string()));
        }
        // Some servers move large attachments into a Binary. Follow only this server's own.
        let Some(u) = a["url"].as_str() else { return Ok(None) };
        let rel = u.strip_prefix(&format!("{}/", self.base)).unwrap_or(u);
        if !rel.starts_with("Binary/") {
            return Ok(None);
        }
        Ok(self.call("GET", rel, None)?.1["data"].as_str().map(str::to_string))
    }

    fn documents(&self, query: &str) -> Res<Vec<Value>> {
        let mut out = Vec::new();
        let mut page = format!("DocumentReference?{query}");
        for _ in 0..100 {
            let (code, v) = self.call("GET", &page, None)?;
            if code >= 400 {
                return Err(refused(code, &v, "The server would not search."));
            }
            for e in v["entry"].as_array().into_iter().flatten() {
                let mut d = e["resource"].clone();
                if let Some(data) = self.attachment(&d)? {
                    d["content"][0]["attachment"]["data"] = json!(data);
                    out.push(d);
                }
            }
            let next = v["link"].as_array().into_iter().flatten().find(|l| l["relation"] == "next").and_then(|l| l["url"].as_str()).unwrap_or("");
            // Only ever on the server that was set up: the sign-in goes with each request.
            match next.strip_prefix(self.base.as_str()) {
                Some(r) if r.starts_with(['/', '?']) => page = next.to_string(),
                _ => break,
            }
        }
        Ok(out)
    }
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn plain(kind: &str) -> String {
    match kind {
        "AllergyIntolerance" => "allergies".into(),
        "Condition" => "injuries".into(),
        "Procedure" => "treatments".into(),
        "MedicationAdministration" => "medications".into(),
        "Observation" => "vitals".into(),
        "DocumentReference" => "photos and the entry log".into(),
        "Composition" => "the card summary".into(),
        "Provenance" => "how entries were made".into(),
        k => k.to_lowercase(),
    }
}
fn reason(v: &Value) -> String {
    let i = &v["issue"][0];
    let t = i["diagnostics"].as_str().or(i["details"]["text"].as_str()).unwrap_or("no reason given");
    t.chars().take(160).collect()
}
fn refused(code: u16, v: &Value, what: &str) -> Fail {
    Fail::Refused(match code {
        401 => "The server did not accept the sign-in. Check it in Settings.".into(),
        403 => "The server does not allow this sign-in to write records.".into(),
        429 => "The server is busy. TacCare will try again later.".into(),
        500.. => "The server has a problem right now. TacCare will try again later.".into(),
        _ if v.is_null() => what.to_string(),
        _ => format!("{what} {}", reason(v)),
    })
}

/// What sync needs from the phone while it runs.
pub struct Job<'a> {
    pub store: &'a Mutex<Store>,
    pub device: String,
    pub now: &'a (dyn Fn() -> Ms + Sync),
    /// False once radio silence is on. Checked before every request.
    pub go: &'a (dyn Fn() -> bool + Sync),
}

impl Job<'_> {
    fn store<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, taccare_store::Error>) -> Res<T> {
        Ok(f(&mut self.store.lock().unwrap_or_else(|p| p.into_inner()))?)
    }
    fn check(&self) -> Res<()> {
        if (self.go)() { Ok(()) } else { Err(Fail::Stopped) }
    }
}

pub fn test(s: &Server) -> SyncReport {
    match Client::connect(s) {
        Ok(_) if s.adapter == "simplr" => SyncReport { message: SIMPLR_NOTE.into(), ..Default::default() },
        Ok(c) => SyncReport { ok: true, message: format!("Connected to {}.", c.software), ..Default::default() },
        Err(e) => SyncReport { message: e.words(), ..Default::default() },
    }
}

pub fn run(job: &Job, s: &Server) -> SyncReport {
    let mut r = SyncReport { at: (job.now)(), ..Default::default() };
    if s.adapter == "simplr" {
        r.message = SIMPLR_NOTE.into();
        return r;
    }
    match go(job, s, &mut r) {
        Ok(()) => {
            r.ok = true;
            r.message = if r.kept_back.is_empty() { "Up to date.".into() } else { "Sent, except for what is listed here.".into() };
        }
        Err(e) => r.message = e.words(),
    }
    r.kept_back.sort();
    r.kept_back.dedup();
    r
}

fn go(job: &Job, s: &Server, r: &mut SyncReport) -> Res<()> {
    job.check()?;
    let c = Client::connect(s)?;
    let ctx = Ctx { device: job.device.clone(), ..Default::default() };
    let ids = job.store(|s| s.pending())?;
    // Every casualty's urgent facts go before any casualty's details.
    for urgent in [true, false] {
        for id in &ids {
            let (new, _) = job.store(|s| s.unsent(id))?;
            let events = job.store(|s| s.events(id))?;
            let new: HashSet<&str> = new.iter().map(String::as_str).collect();
            let mut todo: Vec<&Event> = events.iter().filter(|e| new.contains(e.id.as_str()) && (!urgent || fhir::priority(&e.body) <= 1)).collect();
            todo.sort_by_key(|e| fhir::priority(&e.body));
            let mut batches: Vec<&[&Event]> = todo.chunks(BATCH).collect();
            if batches.is_empty() && !urgent {
                batches.push(&[]); // something changed that was sent earlier
            }
            for b in batches {
                job.check()?;
                let (_, resend) = job.store(|s| s.unsent(id))?;
                if b.is_empty() && resend.is_empty() {
                    continue;
                }
                let mut again: HashSet<String> = resend.iter().cloned().collect();
                // An entry can be voided while its own upload is on the air. The void is then
                // the only trace, so its target always goes again.
                for e in b {
                    if let Body::Void { target } | Body::Confirm { target } = &e.body {
                        if !new.contains(target.as_str()) {
                            again.insert(target.clone());
                        }
                    }
                }
                let send: Vec<&str> = b.iter().map(|e| e.id.as_str()).collect();
                let again: Vec<&str> = again.iter().map(String::as_str).collect();
                r.kept_back.extend(c.send(&fhir::bundle(&events, &send, &again, &ctx))?);
                let done: Vec<String> = send.iter().chain(&again).map(|s| s.to_string()).collect();
                job.store(|s| s.mark_sent(&done))?;
                r.sent += send.len() as u32;
            }
        }
    }
    photos(job, &c, &ctx, r)?;
    let mut touched: HashSet<String> = ids.into_iter().collect();
    if s.download {
        touched.extend(download(job, &c, r)?);
    }
    for id in &touched {
        verify(job, &c, id)?;
    }
    Ok(())
}

fn logs(c: &Client, id: &str) -> Res<Vec<Event>> {
    let Some(pat) = c.find("Patient", &fhir::patient_id(id))? else { return Ok(vec![]) };
    let q = format!("patient={}&type={}&_count=50", enc(&pat), enc(&format!("{SYS}|{}", fhir::LOG_TYPE)));
    Ok(c.documents(&q)?.iter().filter_map(fhir::read_log).flatten().filter(|e| e.casualty == id).collect())
}

/// Read the server's copy back. Only a record proven to be there may ever be offloaded.
fn verify(job: &Job, c: &Client, id: &str) -> Res<()> {
    job.check()?;
    let held: HashMap<String, Event> = logs(c, id)?.into_iter().map(|e| (e.id.clone(), e)).collect();
    let mine = job.store(|s| s.events(id))?;
    if fhir::shareable(&mine).iter().all(|e| held.get(&e.id) == Some(*e)) {
        job.store(|s| s.mark_verified(id, mine.len(), (job.now)()))?;
    }
    Ok(())
}

fn photos(job: &Job, c: &Client, ctx: &Ctx, r: &mut SyncReport) -> Res<()> {
    let mut who: HashMap<String, Option<(String, String)>> = HashMap::new();
    for p in job.store(|s| s.unsent_photos())? {
        job.check()?;
        if !who.contains_key(&p.casualty) {
            let a = c.find("Patient", &fhir::patient_id(&p.casualty))?;
            let b = c.find("Encounter", &fhir::encounter_id(&p.casualty))?;
            who.insert(p.casualty.clone(), a.zip(b));
        }
        let Some((pat, enc_)) = who[&p.casualty].clone() else { continue };
        let jpeg = job.store(|s| s.photo(&p.id, false))?;
        let doc = fhir::photo_document(&p.casualty, &p.id, p.created, &jpeg, &pat, &enc_, ctx);
        let key = doc["identifier"][0]["value"].as_str().unwrap_or("").to_string();
        let held = |c: &Client| -> Res<bool> { Ok(c.documents(&format!("identifier={}", enc(&format!("{SYS}|{key}"))))?.iter().any(|d| d["content"][0]["attachment"]["data"] == doc["content"][0]["attachment"]["data"])) };
        // Already there if the answer to an earlier upload was lost.
        if !held(c)? {
            let (code, v) = c.call("POST", "DocumentReference", Some(&doc))?;
            if code >= 300 {
                r.kept_back.push(format!("A photo was refused: {}", reason(&v)));
                continue;
            }
            if !held(c)? {
                r.kept_back.push("A photo did not arrive whole. It will be sent again.".into());
                continue;
            }
        }
        job.store(|s| s.mark_photo_sent(&p.id))?;
        r.photos += 1;
    }
    Ok(())
}

/// Entries that other TacCare devices made for casualties still open on this phone.
fn download(job: &Job, c: &Client, r: &mut SyncReport) -> Res<Vec<String>> {
    let open: Vec<String> = job.store(|s| s.cards())?.into_iter().filter(|c| !c.closed).map(|c| c.casualty).collect();
    let mut changed = Vec::new();
    for id in open {
        job.check()?;
        let mut seen = HashSet::new();
        let theirs: Vec<Event> = logs(c, &id)?.into_iter().filter(|e| seen.insert(e.id.clone())).collect();
        let n = job.store(|s| s.merge(&theirs, true))?;
        if n > 0 {
            r.received += n as u32;
            changed.push(id);
        }
    }
    Ok(changed)
}

/// Bring back a casualty that was removed from this phone to save space, photos included.
/// Returns how many photos could not be brought back.
pub fn restore(job: &Job, s: &Server, id: &str) -> Res<usize> {
    job.check()?;
    let c = Client::connect(s)?;
    let mut seen = HashSet::new();
    let events: Vec<Event> = logs(&c, id)?.into_iter().filter(|e| seen.insert(e.id.clone())).collect();
    if events.is_empty() {
        return Err(Fail::Refused("The server no longer has this casualty.".into()));
    }
    job.store(|s| s.merge(&events, true))?;
    let mut missing: HashSet<&str> = events.iter().filter_map(|e| match &e.body { Body::Photo { photo, .. } => Some(photo.as_str()), _ => None }).collect();
    if let Some(pat) = c.find("Patient", &fhir::patient_id(id))? {
        job.check()?;
        for d in c.documents(&format!("patient={}&type={}&_count=50", enc(&pat), enc("http://loinc.org|72170-4")))? {
            if let Some((photo, at, jpeg)) = fhir::read_photo(id, &d) {
                job.store(|s| {
                    s.add_photo(id, &photo, at, &jpeg, &[])?;
                    s.mark_photo_sent(&photo)
                })?;
                missing.remove(photo.as_str());
            }
        }
    }
    verify(job, &c, id)?;
    Ok(missing.len())
}

/// People the server knows, by DoD ID number or by name. For filling in who someone is, so
/// only identity, allergies and blood type are read.
pub fn people(s: &Server, query: &str) -> Res<Vec<Identity>> {
    let q = query.trim();
    if q.len() < 2 {
        return Ok(vec![]);
    }
    let c = Client::connect(s)?;
    let digits = q.chars().all(|c| c.is_ascii_digit());
    let mut form = vec![("_count", "10".to_string())];
    if digits {
        form.push(("identifier", format!("{}|{q}", fhir::DOD_ID)));
    } else {
        // "last, first" or "last first"
        let mut w = q.split([',', ' ']).filter(|w| !w.is_empty());
        form.push(("family", w.next().unwrap_or("").to_string()));
        if let Some(g) = w.next() {
            form.push(("given", g.to_string()));
        }
    }
    let found = c.search("Patient", &form)?;
    let mut out = Vec::new();
    for p in found.into_iter().filter(|p| p["resourceType"] == "Patient").take(10) {
        let who = format!("Patient/{}", p["id"].as_str().unwrap_or(""));
        let mut all = vec![p];
        // Without this answer the allergy box must stay empty, so a failure is not "none".
        all.extend(c.search("AllergyIntolerance", &[("patient", who.clone())]).unwrap_or_default());
        all.extend(c.search("Observation", &[("patient", who), ("code", "http://loinc.org|882-1".into())]).unwrap_or_default());
        out.extend(fhir::import(&all).into_iter().find_map(|(_, b)| match b { Body::Identity { id } => Some(id), _ => None }));
    }
    Ok(out)
}

pub mod fetch;
#[cfg(test)]
mod live;
