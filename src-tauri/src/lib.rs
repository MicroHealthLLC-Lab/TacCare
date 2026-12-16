//! The app shell: owns the encrypted store and answers the screens.
mod link;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use taccare_core::api::*;
use taccare_core::{Author, Event};
use taccare_store::{State as Vault, Store, Stub, Unlock, Usage};
use taccare_speech::Speech;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_taccare::{Fail, PhoneExt};

type Res<T> = Result<T, String>;

pub struct App {
    pub store: Arc<Mutex<Store>>,
    pub device: String,
    speech: Arc<Mutex<Ears>>,
    /// Radio silence, readable without the store so that it can stop a sync in progress.
    quiet: Arc<AtomicBool>,
    syncing: Arc<AtomicBool>,
    eyes: Mutex<Eyes>,
    /// The AI does one thing at a time.
    looking: Mutex<()>,
    /// People waiting for an answer. Notes and photos stand back while there are any.
    asking: AtomicUsize,
    link: link::Link,
}

/// The photo model as the app sees it. The model itself lives in the phone plugin.
#[derive(Default)]
struct Eyes {
    loaded: bool,
    used: Option<Instant>,
    progress: Option<u64>,
}
const VISION_FILE: &str = "gemma-4-E2B-it.litertlm";
const VISION_URL: &str = "https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/main/gemma-4-E2B-it.litertlm";
const VISION_SIZE: u64 = 2_481_831_936;
const VISION_SHA: &str = "3bbd6af6e175fec302cf1a0ebbbf13a0dd15a446215e20abec980042d9f27415";
/// Phones sold as 6 GB report about 5.4 to 5.7.
const VISION_RAM_MB: u32 = 5200;
const EYES_IDLE: Duration = Duration::from_secs(30);

/// The speech model, in memory only around the time it is used.
#[derive(Default)]
struct Ears {
    model: Option<Speech>,
    used: Option<Instant>,
}
static EARS: &[u8] = include_bytes!("../../models/ggml-tiny.en-q8_0.bin");
const EARS_IDLE: Duration = Duration::from_secs(120);

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The phone's secure hardware, seen from the store.
#[cfg(mobile)]
struct Chip(AppHandle);
#[cfg(mobile)]
impl taccare_store::Hardware for Chip {
    fn seal(&self, d: &[u8]) -> Result<Vec<u8>, String> {
        self.0.phone().device_seal(d).map_err(say)
    }
    fn open(&self, d: &[u8]) -> Result<Vec<u8>, String> {
        self.0.phone().device_open(d).map_err(say)
    }
    fn destroy(&self) {
        self.0.phone().destroy_keys()
    }
}

pub fn say(f: Fail) -> String {
    match f {
        Fail::Cancelled => "Cancelled.".into(),
        Fail::Changed => "Face or fingerprint changed on this phone. Use your PIN, then turn it on again in Settings.".into(),
        Fail::Unavailable => "This phone cannot do that.".into(),
        Fail::Other(m) => m,
    }
}

/// Run storage or hardware work off the main thread, with the store locked for its length.
async fn with<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&mut Store, &AppHandle) -> Res<T> + Send + 'static) -> Res<T> {
    let (store, app) = (app.state::<App>().store.clone(), app.clone());
    tauri::async_runtime::spawn_blocking(move || {
        // A panic elsewhere must not stop the medic from recording.
        let mut s = store.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut s, &app)
    })
    .await
    .map_err(|_| "TacCare hit a problem. Try again.".to_string())?
}
fn e(e: taccare_store::Error) -> String {
    e.to_string()
}
fn prefs(s: &Store) -> Prefs {
    s.get_plain("prefs").unwrap_or_default()
}

#[tauri::command]
async fn boot(app: AppHandle) -> Res<Boot> {
    with(&app, |s, app| {
        let info = app.phone().info();
        let p = prefs(s);
        app.phone().secure_screen(p.block_screenshots);
        Ok(Boot {
            state: match s.state() { Vault::NotSetUp => "setup", Vault::Locked => "locked", Vault::Unlocked => "open" }.into(),
            device: app.state::<App>().device.clone(),
            prefs: p,
            bio_state: info.bio,
            platform: std::env::consts::OS.into(),
            ram_mb: info.ram_mb,
        })
    })
    .await
}

#[tauri::command]
async fn setup(app: AppHandle, pin: String, duress: Option<String>, profile: Profile) -> Res<()> {
    with(&app, move |s, _| {
        s.setup(&pin, duress.as_deref()).map_err(e)?;
        s.put("profile", &profile).map_err(e)
    })
    .await
}

#[tauri::command]
async fn unlock(app: AppHandle, pin: String) -> Res<Unlock> {
    with(&app, move |s, app| {
        let r = s.unlock_pin(&pin, now()).map_err(e)?;
        if r == Unlock::Open {
            let mut p = prefs(s);
            // A duress PIN leaves a new, empty store with no name on it.
            if s.get::<Profile>("profile").map_err(e)?.is_none() {
                s.put("profile", &Profile { id: uuid::Uuid::new_v4().to_string(), role: "other".into(), ..Default::default() }).map_err(e)?;
                app.phone().clear_web_data();
            }
            if p.capture_risk {
                p.capture_risk = false;
                s.put_plain("prefs", &p).map_err(e)?;
            }
        }
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn unlock_bio(app: AppHandle) -> Res<bool> {
    let blob: Option<String> = with(&app, |s, _| Ok(if prefs(s).capture_risk { None } else { s.get_plain("bio") })).await?;
    let Some(blob) = blob else { return Ok(false) };
    let blob = B64.decode(blob).map_err(|_| "Use your PIN.")?;
    // The prompt stays up as long as the user likes, so the store is not held meanwhile:
    // recording without unlocking has to keep working behind it.
    let a = app.clone();
    let key = tauri::async_runtime::spawn_blocking(move || a.phone().bio_open(&blob)).await.map_err(|_| "Use your PIN.")?;
    match key {
        Ok(k) => {
            let k = zeroize::Zeroizing::new(k);
            with(&app, move |s, _| s.unlock_key(&k).map(|_| true).map_err(e)).await
        }
        Err(Fail::Cancelled) => Ok(false),
        Err(f) => Err(say(f)),
    }
}

#[tauri::command]
async fn set_bio(app: AppHandle, on: bool) -> Res<bool> {
    let key = with(&app, |s, _| s.export_key().map_err(e)).await?;
    let a = app.clone();
    let blob = if on { Some(tauri::async_runtime::spawn_blocking(move || a.phone().bio_seal(&*key)).await.map_err(|_| "Try again.")?.map_err(say)?) } else { None };
    with(&app, move |s, _| {
        s.put_plain("bio", &blob.map(|b| B64.encode(b))).map_err(e)?;
        Ok(on)
    })
    .await
}

/// Asked again each time TacCare comes back to the front: a finger may have been added.
#[tauri::command]
async fn bio_state(app: AppHandle) -> String {
    tauri::async_runtime::spawn_blocking(move || app.phone().info().bio).await.unwrap_or_default()
}
#[tauri::command]
async fn bio_enroll(app: AppHandle) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || app.phone().bio_enroll()).await.map_err(|_| "Try again.")?.map_err(say)
}

#[tauri::command]
async fn change_pin(app: AppHandle, pin: String) -> Res<()> {
    with(&app, move |s, _| s.set_pins(&pin, None).map_err(e)).await
}

#[tauri::command]
async fn lock(app: AppHandle) -> Res<()> {
    with(&app, |s, _| {
        s.lock();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn capture_done(app: AppHandle) -> Res<()> {
    with(&app, |s, _| {
        s.seal_capture();
        Ok(())
    })
    .await
}

#[tauri::command]
async fn casualties(app: AppHandle) -> Res<Vec<Rec>> {
    with(&app, |s, _| {
        let cards = s.cards().map_err(e)?;
        cards.into_iter().map(|c| Ok(Rec { events: s.events(&c.casualty).map_err(e)?, id: c.casualty, number: c.number })).collect()
    })
    .await
}

#[tauri::command]
async fn new_casualty(app: AppHandle, author: Author) -> Res<Rec> {
    with(&app, move |s, app| {
        let id = s.new_casualty(now(), &author, &app.state::<App>().device).map_err(e)?;
        let events = s.events(&id).map_err(e)?;
        let number = match events.first().map(|x| &x.body) { Some(taccare_core::Body::Created { number }) => *number, _ => 0 };
        Ok(Rec { id, number, events })
    })
    .await
}

#[tauri::command]
async fn append(app: AppHandle, events: Vec<Event>) -> Res<()> {
    with(&app, move |s, _| s.append(&events, false).map(|_| ()).map_err(e)).await
}

#[tauri::command]
async fn merge(app: AppHandle, events: Vec<Event>) -> Res<Rec> {
    with(&app, move |s, _| {
        let id = events.first().map(|x| x.casualty.clone()).ok_or("Nothing to add.")?;
        s.merge(&events, false).map_err(e)?;
        let card = s.cards().map_err(e)?.into_iter().find(|c| c.casualty == id).ok_or("Nothing to add.")?;
        Ok(Rec { events: s.events(&id).map_err(e)?, number: card.number, id })
    })
    .await
}

/// Only these may be read or written by the screens.
const SECRETS: &[&str] = &["profile", "roster", "roster_maps", "server", "units"];

#[tauri::command]
async fn secret_get(app: AppHandle, k: String) -> Res<Option<Value>> {
    if !SECRETS.contains(&k.as_str()) {
        return Err("Unknown setting.".into());
    }
    with(&app, move |s, _| s.get(&k).map_err(e)).await
}

#[tauri::command]
async fn secret_put(app: AppHandle, k: String, v: Value) -> Res<()> {
    if !SECRETS.contains(&k.as_str()) {
        return Err("Unknown setting.".into());
    }
    with(&app, move |s, _| s.put(&k, &v).map_err(e)).await
}

#[tauri::command]
async fn prefs_put(app: AppHandle, prefs: Prefs) -> Res<()> {
    // Before waiting for the store: silence has to take effect at once.
    if prefs.radio_silent {
        app.state::<App>().quiet.store(true, Ordering::SeqCst);
    }
    with(&app, move |s, app| {
        app.phone().secure_screen(prefs.block_screenshots);
        app.state::<App>().quiet.store(prefs.radio_silent, Ordering::SeqCst);
        s.put_plain("prefs", &prefs).map_err(e)
    })
    .await
}

#[tauri::command]
async fn wipe(app: AppHandle) -> Res<()> {
    with(&app, |s, app| {
        s.wipe();
        app.phone().clear_web_data();
        s.reset().map_err(e)
    })
    .await
}

#[tauri::command]
async fn photo_add(app: AppHandle, casualty: String, id: String, jpeg: String, thumb: String) -> Res<()> {
    with(&app, move |s, app| {
        let (j, t) = (B64.decode(jpeg).map_err(|_| "Bad picture.")?, B64.decode(thumb).map_err(|_| "Bad picture.")?);
        s.add_photo(&casualty, &id, now(), &j, &t).map_err(e)?;
        // Saved first. Describing it is extra, happens later, and may fail quietly.
        if prefs(s).ai && prefs(s).photo_ai && vision_path(app)?.exists() {
            let app = app.clone();
            std::thread::spawn(move || look(&app, &casualty, &id));
        }
        Ok(())
    })
    .await
}

#[tauri::command]
async fn photo_get(app: AppHandle, id: String, thumb: bool) -> Res<String> {
    with(&app, move |s, _| s.photo(&id, thumb).map(|b| B64.encode(b)).map_err(e)).await
}

#[tauri::command]
async fn stubs(app: AppHandle) -> Res<Vec<Stub>> {
    with(&app, |s, _| s.stubs().map_err(e)).await
}

#[tauri::command]
async fn usage(app: AppHandle) -> Res<Usage> {
    with(&app, |s, _| s.usage().map_err(e)).await
}

#[tauri::command]
async fn offload_now(app: AppHandle) -> Res<u64> {
    with(&app, |s, _| s.offload(0, true).map_err(e)).await
}

#[tauri::command]
async fn recognize(app: AppHandle, jpeg: String, codes: Option<bool>) -> Res<Seen> {
    tauri::async_runtime::spawn_blocking(move || app.phone().recognize(&jpeg, codes.unwrap_or(false)).map_err(say)).await.map_err(|_| "Try again.".to_string())?
}

#[tauri::command]
async fn read_pdf(app: AppHandle, pdf: String) -> Res<Seen> {
    tauri::async_runtime::spawn_blocking(move || app.phone().read_pdf(&pdf).map_err(say)).await.map_err(|_| "Try again.".to_string())?
}

#[tauri::command]
async fn haptic(app: AppHandle, ms: u32) {
    app.phone().haptic(ms);
}

#[tauri::command]
async fn share_template(app: AppHandle) -> Res<()> {
    let x = B64.encode(include_bytes!("../../docs/roster/roster-template.xlsx"));
    app.phone().share("TacCare roster template.xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", &x).map_err(say)
}

fn vision_path(app: &AppHandle) -> Res<std::path::PathBuf> {
    Ok(app.path().app_data_dir().map_err(|_| "No storage.")?.join("models").join(VISION_FILE))
}
fn relock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
/// Times the model was started and the app did not live to say it finished.
fn vision_falls(app: &AppHandle) -> u32 {
    relock(&app.state::<App>().store).get_plain("vision_falls").unwrap_or(0)
}
fn set_vision_falls(app: &AppHandle, n: u32) {
    let _ = relock(&app.state::<App>().store).put_plain("vision_falls", &n);
}
fn drop_eyes(app: &AppHandle) {
    relock(&app.state::<App>().eyes).loaded = false;
    app.phone().vision_unload();
}

#[tauri::command]
async fn models(app: AppHandle) -> Res<Models> {
    tauri::async_runtime::spawn_blocking(move || {
        let ram = app.phone().info().ram_mb;
        let falls = vision_falls(&app);
        let e = relock(&app.state::<App>().eyes).progress;
        let supported = cfg!(mobile) && ram >= VISION_RAM_MB && falls < 2;
        Ok(Models {
            speech: true,
            vision: vision_path(&app)?.exists(),
            vision_supported: supported,
            vision_loaded: relock(&app.state::<App>().eyes).loaded,
            vision_mb: (VISION_SIZE / 1_000_000) as u32,
            note: match e {
                Some(n) => format!("Downloading: {}%", n * 100 / VISION_SIZE),
                None if falls >= 2 => "The AI closed the app twice on this phone, so it is off. Everything else still works.".into(),
                None if !supported => "This phone does not have enough memory for the AI. Everything else still works.".into(),
                None => String::new(),
            },
        })
    })
    .await
    .map_err(|_| "Try again.".to_string())?
}

#[tauri::command]
async fn install_vision(app: AppHandle) -> Res<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<App>();
        if st.quiet.load(Ordering::SeqCst) {
            return Err("Radio silence is on.".to_string());
        }
        if !app.phone().info().wifi {
            return Err("Connect to Wi-Fi first. The file is about 2.5 GB.".into());
        }
        {
            let mut e = relock(&st.eyes);
            if e.progress.is_some() {
                return Err("Already downloading.".into());
            }
            e.progress = Some(0);
        }
        let r = taccare_sync::fetch::fetch(VISION_URL, &vision_path(&app)?, VISION_SIZE, VISION_SHA, &|n| {
            relock(&st.eyes).progress = Some(n);
            !st.quiet.load(Ordering::SeqCst)
        });
        relock(&st.eyes).progress = None;
        r.map_err(|e| match e {
            taccare_sync::Fail::Offline => "The connection dropped. Tap again to continue from where it stopped.".into(),
            taccare_sync::Fail::Stopped => "Download stopped.".into(),
            e => e.words(),
        })
    })
    .await
    .map_err(|_| "Try again.".to_string())?
}

/// Test builds only: describes TACCARE_LOOK/photo.jpg with TACCARE_LOOK/model.litertlm and
/// writes what happened beside them. The iPhone simulator has no other way in.
#[cfg(feature = "inspect")]
fn look_test(app: AppHandle) {
    let Ok(dir) = std::env::var("TACCARE_LOOK") else { return };
    std::thread::spawn(move || {
        let dir = std::path::PathBuf::from(dir);
        let t = Instant::now();
        let r = (|| -> Result<String, String> {
            let jpeg = B64.encode(std::fs::read(dir.join("photo.jpg")).map_err(|e| e.to_string())?);
            app.phone().vision_load(&dir.join("model.litertlm").to_string_lossy()).map_err(|e| format!("load: {e:?}"))?;
            let loaded = t.elapsed();
            let a = app.phone().vision_ask(&jpeg, taccare_core::photo::PROMPT).map_err(|e| format!("ask: {e:?}"))?;
            app.phone().vision_unload();
            Ok(format!("loaded in {loaded:.1?}, answered in {:.1?}\nsuggestions: {:?}\nraw: {a}", t.elapsed() - loaded, taccare_core::photo::parse(&a)))
        })();
        let _ = std::fs::write(dir.join("result.txt"), r.unwrap_or_else(|e| format!("FAILED {e}")));
    });
}

/// Someone is waiting for this answer, or it can wait for a quiet moment.
#[derive(Clone, Copy, PartialEq)]
enum When {
    Now,
    Later,
}

/// One question to the model on this phone, with or without a picture. One at a time, and a
/// question someone is waiting for goes before notes and photos.
fn think(app: &AppHandle, when: When, jpeg: &str, prompt: &str) -> Res<Result<String, tauri_plugin_taccare::Fail>> {
    let st = app.state::<App>();
    let _one = if when == When::Now {
        st.asking.fetch_add(1, Ordering::SeqCst);
        let g = relock(&st.looking);
        st.asking.fetch_sub(1, Ordering::SeqCst);
        g
    } else {
        loop {
            if st.asking.load(Ordering::SeqCst) == 0 {
                match st.looking.try_lock() {
                    Ok(g) => break g,
                    Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
                    Err(_) => {}
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    };
    let path = vision_path(app)?;
    if !path.exists() {
        return Err("The AI is not installed. See Settings, About.".into());
    }
    let info = app.phone().info();
    if info.ram_mb < VISION_RAM_MB || vision_falls(app) >= 2 {
        return Err("This phone cannot run the AI.".into());
    }
    if info.hot || (info.battery >= 0.0 && info.battery < 0.15 && !info.charging) {
        return Err("The phone is too hot or low on battery for the AI.".into());
    }
    // Two models at once is too much for phones this size. Speech can be dropped if idle;
    // if someone is talking, the photo waits.
    if info.ram_mb <= 8500 {
        *relock(&st.speech) = Ears::default();
    }
    let falls = vision_falls(app);
    set_vision_falls(app, falls + 1);
    let answer = (|| {
        app.phone().vision_load(&path.to_string_lossy())?;
        relock(&st.eyes).loaded = true;
        app.phone().vision_ask(jpeg, prompt)
    })();
    set_vision_falls(app, falls.min(if answer.is_ok() { 0 } else { falls }));
    relock(&st.eyes).used = Some(Instant::now());
    Ok(answer)
}

/// The file is here, the phone is able, and the person has not turned it off.
fn can_think(app: &AppHandle) -> bool {
    let on = prefs(&relock(&app.state::<App>().store)).ai;
    on && vision_path(app).is_ok_and(|p| p.exists()) && vision_falls(app) < 2 && app.phone().info().ram_mb >= VISION_RAM_MB
}

/// The AI's plainer wording of a guideline passage. Off: over 160 questions it never used a
/// number that was not there, and still told people not to pack a wound, because that is the
/// rule for an open skull. No check of words or numbers catches that. See docs/CHAT.md.
const WORDING: bool = false;

/// Finds what the guidelines say. Decides by itself when they say nothing.
#[tauri::command]
async fn chat_find(app: AppHandle, question: String) -> Res<Told> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut t = find(&app, &question);
        // Only worth the wait when search is not sure by itself.
        t.can_ask = matches!(t.from.as_str(), "pick" | "no") && can_think(&app) || t.from == "near" && !t.passages.is_empty() && can_think(&app);
        Ok(t)
    })
    .await
    .map_err(|_| "Try again.".to_string())?
}
fn find(app: &AppHandle, question: &str) -> Told {
        let f = taccare_guide::search(question);
        let quote = |n: usize| f.hits.iter().take(n).map(|h| quoted(h.passage, question)).collect::<Vec<_>>();
        match f.verdict() {
            taccare_guide::Verdict::Answer if f.clear() => Told { from: "guide".into(), text: String::new(), passages: quote(3), can_word: WORDING && can_think(app), ..Default::default() },
            taccare_guide::Verdict::Answer => Told { from: "pick".into(), text: "Which of these do you mean?".into(), passages: quote(3), ..Default::default() },
            taccare_guide::Verdict::NotMentioned => Told { from: "near".into(), text: format!("The TCCC guidelines do not cover \u{201c}{}\u{201d}. Ask a medic.", f.missing()), ..Default::default() },
            taccare_guide::Verdict::No if f.closeness >= 0.585 => Told { from: "near".into(), text: "I could not match that to the TCCC guidelines. These parts are closest.".into(), passages: quote(3), ..Default::default() },
            taccare_guide::Verdict::No => Told { from: "no".into(), text: taccare_core::ask::NOT_THERE.into(), ..Default::default() },
        }
}

fn quoted(p: &taccare_guide::Passage, question: &str) -> Quote {
    Quote { lead: taccare_guide::lead(question, p), cite: p.cite(), title: p.title.into(), text: p.text.into() }
}

/// Search was not sure, so the AI reads the question too. When both name the same passage,
/// that is the answer. Otherwise the person chooses: what the AI finds alone is never put
/// forward as the answer. `None`: it adds nothing.
#[tauri::command]
async fn chat_understand(app: AppHandle, question: String, about: String) -> Res<Option<Told>> {
    later(move || {
        use taccare_core::ai;
        let question: String = question.chars().take(300).collect();
        let f = taccare_guide::search(&question);
        // A named drug or thing the guidelines do not have stays refused.
        if !can_think(&app) || f.verdict() == taccare_guide::Verdict::NotMentioned {
            return Ok(None);
        }
        let ask = |p: &str| think(&app, When::Now, "", p).map(|r| r.ok());
        if !ask(&ai::about_prompt(&question))?.is_some_and(|a| ai::about_read(&a)) {
            return Ok(None);
        }
        let titles: Vec<String> = taccare_guide::passages().iter().map(|p| p.contents()).collect();
        let Some(a) = ask(&ai::pick_prompt(&question, &titles, &about))? else { return Ok(None) };
        let n: Vec<usize> = ai::numbers(&a, titles.len()).into_iter().map(|n| n - 1).collect();
        let (sure, v) = taccare_guide::settle(&f, &n);
        let passages: Vec<Quote> = v.into_iter().map(|p| quoted(p, &question)).collect();
        Ok((!n.is_empty() && !passages.is_empty()).then(|| if sure { Told { from: "guide".into(), passages, ..Default::default() } } else { Told { from: "pick".into(), text: if f.verdict() == taccare_guide::Verdict::Answer { "Which of these do you mean?" } else { "It may be one of these. If not, it is not in the guidelines." }.into(), passages, ..Default::default() } }))
    })
    .await
}

/// Blocking work off the main thread.
async fn later<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| "Try again.".to_string())?
}

/// Findings and treatments a note seems to hold. Offered, never recorded here.
#[tauri::command]
async fn ai_note(app: AppHandle, note: String) -> Res<Vec<taccare_core::ai::Offer>> {
    later(move || {
        let note: String = note.chars().take(600).collect();
        if !can_think(&app) || taccare_core::ai::parts(&note).is_empty() {
            return Ok(vec![]);
        }
        let a = think(&app, When::Later, "", &taccare_core::ai::notes_prompt(&note))?.map_err(say)?;
        Ok(taccare_core::ai::notes_read(&a, &note))
    })
    .await
}

/// Which of the answers on screen was meant: its place in the list, or `None`.
#[tauri::command]
async fn ai_answer(app: AppHandle, asked: String, choices: Vec<String>, said: String) -> Res<Option<usize>> {
    later(move || {
        if !can_think(&app) {
            return Ok(None);
        }
        let said: String = said.chars().take(300).collect();
        let a = think(&app, When::Now, "", &taccare_core::ai::answer_prompt(&asked, &choices, &said))?.map_err(say)?;
        Ok(taccare_core::ai::numbers(&a, choices.len()).first().map(|n| n - 1))
    })
    .await
}

#[tauri::command]
async fn ai_columns(app: AppHandle, cols: Vec<(usize, String, Vec<String>)>, taken: Vec<taccare_core::roster::Field>) -> Res<std::collections::BTreeMap<usize, taccare_core::roster::Field>> {
    later(move || {
        let (mut out, mut used) = (std::collections::BTreeMap::new(), taken);
        for (i, head, values) in cols.iter().take(8) {
            let Some((p, offered)) = taccare_core::ai::column_prompt(head, values, &used) else { continue };
            if !can_think(&app) { break }
            // A field is used once.
            if let Some(f) = taccare_core::ai::column_read(&think(&app, When::Now, "", &p)?.map_err(say)?, &offered) {
                used.push(f);
                out.insert(*i, f);
            }
        }
        Ok(out)
    })
    .await
}

/// An ID card or dog tag from a picture, with the text the phone has already read off it.
#[tauri::command]
async fn ai_id(app: AppHandle, jpeg: String, lines: Vec<String>) -> Res<Option<taccare_core::ai::IdRead>> {
    later(move || {
        if !can_think(&app) {
            return Ok(None);
        }
        let a = think(&app, When::Now, &jpeg, &taccare_core::ai::id_prompt(&lines))?.map_err(say)?;
        Ok(taccare_core::ai::id_read(&a, &lines, taccare_core::ident::from_text(&lines).as_ref()))
    })
    .await
}

/// The guideline passages a step of the walk is taken from.
#[tauri::command]
fn chat_cited(cite: String) -> Vec<Quote> {
    taccare_guide::cited(&cite).into_iter().map(|p| Quote { lead: String::new(), cite: p.cite(), title: p.title.into(), text: p.text.into() }).collect()
}

/// Plainer words for an answer already on screen. `None` when the model's words cannot be trusted.
#[tauri::command]
async fn chat_words(app: AppHandle, question: String, passages: Vec<Quote>, record: String) -> Res<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        // Room for the rules, the question and the answer in the model's 2,048 tokens.
        let mut left = 5200usize;
        let given: Vec<(String, String)> = passages.into_iter().take_while(|p| { let fits = p.text.len() <= left; left = left.saturating_sub(p.text.len()); fits }).map(|p| (p.cite, p.text)).collect();
        let record: String = record.chars().take(900).collect();
        // Numbers in the question itself do not count: "Can I give 500 mg?" must not earn a yes.
        let guide = given.iter().map(|g| g.1.as_str()).collect::<Vec<_>>().join("\n");
        let a = think(&app, When::Now, "", &taccare_core::ask::prompt(&question, &given, &record))?.map_err(|_| "The AI stopped. The guideline above still stands.".to_string())?;
        Ok(taccare_core::ask::checked(&a, &guide, &record))
    })
    .await
    .map_err(|_| "Try again.".to_string())?
}

/// Reads aloud and returns when it is done. False if it was stopped or there is no voice.
#[tauri::command]
async fn speak(app: AppHandle, text: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || app.phone().speak(&text)).await.unwrap_or(false)
}
#[tauri::command]
async fn hush(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || app.phone().hush()).await;
}

/// Look at one saved photo and offer what was seen as suggestions.
fn look(app: &AppHandle, casualty: &str, id: &str) -> Res<String> {
    let st = app.state::<App>();
    let jpeg = B64.encode(relock(&st.store).photo(id, false).map_err(e)?);
    let answer = think(app, When::Later, &jpeg, taccare_core::photo::PROMPT)?;
    let answer = answer.map_err(|_| "The photo could not be described. It is saved.".to_string())?;
    let seen = taccare_core::photo::parse(&answer).ok_or("The photo could not be described. It is saved.")?;
    if seen.is_empty() {
        return Ok("Nothing it could name.".into());
    }
    let n = seen.len();
    let items: Vec<taccare_core::Body> = seen.into_iter().map(|text| taccare_core::Body::PhotoFinding { photo: id.into(), text }).collect();
    let _ = app.emit("photo-findings", serde_json::json!({"casualty": casualty, "at": now(), "items": items}));
    Ok(format!("{n} suggestion{} to check.", if n == 1 { "" } else { "s" }))
}

#[tauri::command]
async fn describe_photo(app: AppHandle, casualty: String, id: String) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || look(&app, &casualty, &id)).await.map_err(|_| "Try again.".to_string())?
}

/// Android records natively. iPhone and the browser preview record in the web view.
#[tauri::command]
async fn mic_start(app: AppHandle) -> Res<bool> {
    if !cfg!(target_os = "android") {
        return Ok(false);
    }
    tauri::async_runtime::spawn_blocking(move || app.phone().mic_start()).await.map_err(|_| "Try again.")?.map(|_| true).map_err(say)
}
#[tauri::command]
async fn mic_level(app: AppHandle) -> f64 {
    tauri::async_runtime::spawn_blocking(move || app.phone().mic_level()).await.unwrap_or(0.0)
}
#[tauri::command]
async fn mic_stop(app: AppHandle, keep: bool) -> Res<String> {
    tauri::async_runtime::spawn_blocking(move || app.phone().mic_stop(keep)).await.map_err(|_| "Try again.")?.map_err(say)
}

#[tauri::command]
async fn transcribe(app: AppHandle, pcm: String, expect: Option<String>) -> Res<Said> {
    let ears = app.state::<App>().speech.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Speech wins over photo descriptions when memory is short.
        if relock(&app.state::<App>().eyes).loaded && app.phone().info().ram_mb <= 8500 {
            drop_eyes(&app);
        }
        let pcm = taccare_speech::pcm16(&B64.decode(pcm).map_err(|_| "Bad recording.")?);
        let mut e = ears.lock().unwrap_or_else(|p| p.into_inner());
        if e.model.is_none() {
            e.model = Some(Speech::from_bytes(EARS, taccare_core::voice::SAID)?);
        }
        let out = e.model.as_ref().map_or(Ok(Said::default()), |m| m.transcribe(&pcm, expect.as_deref().unwrap_or(taccare_core::voice::PROMPT)));
        e.used = Some(Instant::now());
        out
    })
    .await
    .map_err(|_| "Speech stopped. Try again.".to_string())?
}

#[tauri::command]
async fn export_pdf(app: AppHandle, casualty: String, offset: Option<i32>) -> Res<()> {
    with(&app, move |s, app| {
        let events = s.events(&casualty).map_err(e)?;
        let card = taccare_core::Card::build(&events);
        let me: Option<Profile> = s.get("profile").map_err(e)?;
        // The last four belongs to whoever is named as first responder, not to whoever prints.
        let last4 = me.filter(|p| card.first_responder.as_ref().is_some_and(|a| a.id == p.id)).map(|p| p.last4).filter(|l| !l.is_empty());
        let pdf = taccare_core::pdf::dd1380(&card, &events, offset, last4.as_deref());
        app.phone().share(&format!("CUI TCCC card {}.pdf", card.label()), "application/pdf", &B64.encode(pdf)).map_err(say)
    })
    .await
}

/// The server, if the phone may talk to it right now; otherwise why not.
fn server(app: &AppHandle) -> Result<(Server, Prefs), String> {
    let st = app.state::<App>();
    if st.quiet.load(Ordering::SeqCst) {
        return Err("Radio silence is on. Nothing was sent.".into());
    }
    let (server, p) = {
        let s = st.store.lock().unwrap_or_else(|p| p.into_inner());
        (s.get::<Server>("server").map_err(e)?.unwrap_or_default(), prefs(&s))
    };
    if server.url.trim().is_empty() {
        return Err("No server is set up.".into());
    }
    let info = app.phone().info();
    if !info.online {
        return Err("No network. Everything is saved on this phone.".into());
    }
    if p.wifi_only && !info.wifi {
        return Err("Waiting for Wi-Fi.".into());
    }
    Ok((server, p))
}

/// Bring a casualty back from the server. Returns how many photos did not come back.
#[tauri::command]
async fn restore(app: AppHandle, id: String) -> Res<usize> {
    tauri::async_runtime::spawn_blocking(move || {
        let (server, _) = server(&app)?;
        let st = app.state::<App>();
        if st.syncing.swap(true, Ordering::SeqCst) {
            return Err("Syncing. Try again in a moment.".into());
        }
        let job = taccare_sync::Job { store: &st.store, device: st.device.clone(), now: &now, go: &|| !st.quiet.load(Ordering::SeqCst) };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| taccare_sync::restore(&job, &server, &id)));
        st.syncing.store(false, Ordering::SeqCst);
        r.map_err(|_| "That did not work. Try again.".to_string())?.map_err(|e| e.words())
    })
    .await
    .map_err(|_| "That did not work. Try again.".to_string())?
}

/// Find a person on the server, by name or DoD ID number.
#[tauri::command]
async fn people_search(app: AppHandle, q: String) -> Res<Vec<taccare_core::Identity>> {
    tauri::async_runtime::spawn_blocking(move || {
        let (server, _) = server(&app)?;
        taccare_sync::people(&server, &q).map_err(|e| match e {
            taccare_sync::Fail::Offline => "No answer from the server.".into(),
            e => e.words(),
        })
    })
    .await
    .map_err(|_| "That did not work. Try again.".to_string())?
}

async fn sync(app: AppHandle, test: bool) -> Res<SyncReport> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<App>();
        let no = |m: &str| Ok(SyncReport { message: m.into(), ..Default::default() });
        let (server, p) = match server(&app) {
            Ok(v) => v,
            Err(m) => return no(&m),
        };
        if test {
            return Ok(taccare_sync::test(&server));
        }
        if st.syncing.swap(true, Ordering::SeqCst) {
            return no("Already syncing.");
        }
        let job = taccare_sync::Job { store: &st.store, device: st.device.clone(), now: &now, go: &|| !st.quiet.load(Ordering::SeqCst) };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| taccare_sync::run(&job, &server)));
        st.syncing.store(false, Ordering::SeqCst);
        let r = r.map_err(|_| "Sync hit a problem. Everything is still on this phone.".to_string())?;
        if r.ok {
            let mut s = st.store.lock().unwrap_or_else(|p| p.into_inner());
            if p.remove_after_days > 0 {
                s.offload_older(now() - p.remove_after_days as i64 * 86_400_000).map_err(e)?;
            }
            s.offload(p.limit_mb as u64 * 1_000_000, false).map_err(e)?;
        }
        Ok(r)
    })
    .await
    .map_err(|_| "Sync hit a problem. Everything is still on this phone.".to_string())?
}
#[tauri::command]
async fn sync_now(app: AppHandle) -> Res<SyncReport> {
    sync(app, false).await
}
#[tauri::command]
async fn sync_test(app: AppHandle) -> Res<SyncReport> {
    sync(app, true).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_taccare::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?.join("vault");
            #[cfg(mobile)]
            let hw = Box::new(Chip(app.handle().clone()));
            #[cfg(desktop)]
            let hw = Box::new(taccare_store::SoftHardware(app.path().app_data_dir()?.join("dev-hw.key")));
            let store = Store::open(&dir, hw).map_err(|e| e.to_string())?;
            let device = store.get_plain("device").unwrap_or_else(|| {
                let d = uuid::Uuid::new_v4().to_string();
                let _ = store.put_plain("device", &d);
                d
            });
            #[cfg(feature = "inspect")]
            look_test(app.handle().clone());
            let speech = Arc::new(Mutex::new(Ears::default()));
            let quiet = Arc::new(AtomicBool::new(prefs(&store).radio_silent));
            app.manage(App { store: Arc::new(Mutex::new(store)), device, speech: speech.clone(), quiet, syncing: Default::default(), eyes: Default::default(), looking: Default::default(), asking: Default::default(), link: Default::default() });
            // try_lock: never take the model away from a transcription in progress.
            let idle = speech.clone();
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(10));
                {
                    let st = handle.state::<App>();
                    let free = st.looking.try_lock();
                    let stale = { let e = relock(&st.eyes); e.loaded && e.used.is_some_and(|t| t.elapsed() > EYES_IDLE) };
                    if free.is_ok() && stale {
                        drop_eyes(&handle);
                    }
                }
                if let Ok(mut e) = idle.try_lock() {
                    if e.used.is_some_and(|t| t.elapsed() > EARS_IDLE) {
                        *e = Ears::default();
                    }
                }
            });
            app.phone().on_low_memory(move || {
                if let Ok(mut e) = speech.try_lock() {
                    *e = Ears::default();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            ai_note, ai_answer, ai_columns, ai_id, chat_understand, chat_find, chat_cited, chat_words, speak, hush, boot, setup, unlock, unlock_bio, set_bio, bio_state, bio_enroll, change_pin, lock, capture_done, restore, people_search, casualties, new_casualty, append, merge, secret_get, secret_put, prefs_put, wipe, photo_add, photo_get, stubs, usage, offload_now, recognize, read_pdf, haptic, share_template, models, install_vision, describe_photo, mic_start, mic_level, mic_stop, transcribe, export_pdf, sync_now, sync_test, link::give_start, link::give_state, link::take_start, link::take_state, link::take_join, link::link_stop
        ])
        .run(tauri::generate_context!())
        .expect("TacCare could not start");
}
