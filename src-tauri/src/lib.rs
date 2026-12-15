//! The app shell: owns the encrypted store and answers the screens.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use taccare_core::api::*;
use taccare_core::{Author, Event};
use taccare_store::{State as Vault, Store, Stub, Unlock, Usage};
use taccare_speech::Speech;
use tauri::{AppHandle, Manager};
use tauri_plugin_taccare::{Fail, PhoneExt};

type Res<T> = Result<T, String>;

pub struct App {
    pub store: Arc<Mutex<Store>>,
    pub device: String,
    speech: Arc<Mutex<Ears>>,
}

/// The speech model, in memory only around the time it is used.
#[derive(Default)]
struct Ears {
    model: Option<Speech>,
    used: Option<Instant>,
}
static EARS: &[u8] = include_bytes!("../../models/ggml-tiny.en-q5_1.bin");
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
            bio_available: info.bio,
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
const SECRETS: &[&str] = &["profile", "roster", "roster_maps", "server"];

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
    with(&app, move |s, app| {
        app.phone().secure_screen(prefs.block_screenshots);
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
    with(&app, move |s, _| {
        let (j, t) = (B64.decode(jpeg).map_err(|_| "Bad picture.")?, B64.decode(thumb).map_err(|_| "Bad picture.")?);
        s.add_photo(&casualty, &id, now(), &j, &t).map_err(e)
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

#[tauri::command]
async fn models() -> Models {
    Models { speech: true, note: "Photo descriptions are not in this version yet.".into(), ..Default::default() }
}

#[tauri::command]
async fn transcribe(app: AppHandle, pcm: String) -> Res<String> {
    let ears = app.state::<App>().speech.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let pcm = taccare_speech::pcm16(&B64.decode(pcm).map_err(|_| "Bad recording.")?);
        let mut e = ears.lock().unwrap_or_else(|p| p.into_inner());
        if e.model.is_none() {
            e.model = Some(Speech::from_bytes(EARS)?);
        }
        let out = e.model.as_ref().map_or(Ok(String::new()), |m| m.transcribe(&pcm, taccare_core::voice::PROMPT));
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

#[tauri::command]
async fn sync_now() -> Res<SyncReport> {
    Ok(SyncReport { message: "No server is set up.".into(), ..Default::default() })
}
#[tauri::command]
async fn sync_test() -> Res<SyncReport> {
    sync_now().await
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
            let speech = Arc::new(Mutex::new(Ears::default()));
            app.manage(App { store: Arc::new(Mutex::new(store)), device, speech: speech.clone() });
            // try_lock: never take the model away from a transcription in progress.
            let idle = speech.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(30));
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
            boot, setup, unlock, unlock_bio, set_bio, change_pin, lock, capture_done, casualties, new_casualty, append, merge, secret_get, secret_put, prefs_put, wipe, photo_add, photo_get, stubs, usage, offload_now, recognize, read_pdf, haptic, share_template, models, transcribe, export_pdf, sync_now, sync_test
        ])
        .run(tauri::generate_context!())
        .expect("TacCare could not start");
}
