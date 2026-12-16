//! Handing casualties to phones nearby. The protocol is in crates/link; this joins it to the
//! store, the phone's Bluetooth and the screens.
use crate::{now, relock, say, App, Res};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use taccare_core::api::{Giving, Profile, Taker, Taking};
use taccare_core::{Author, Body, Event, Method};
use taccare_link::{give, read_ticket, take, Beacon, Fault, Offer, Pass, PhotoRef, Shelf, Stage, Wire};
use taccare_store::Store;
use tauri::{AppHandle, Manager};
use tauri_plugin_taccare::PhoneExt;
use zeroize::Zeroizing;

#[derive(Default)]
pub struct Link {
    /// Goes up each time a screen opens or closes. Work for an older number stops itself.
    run: AtomicU64,
    giving: Mutex<Giving>,
    taking: Mutex<Taking>,
}

struct Pipe {
    app: AppHandle,
    id: i64,
}
impl Wire for Pipe {
    fn send(&mut self, data: &[u8]) -> Result<(), Fault> {
        self.app.phone().link_write(self.id, data).map_err(|_| Fault::Lost)
    }
    fn recv(&mut self, _: usize, wait: Duration) -> Result<Vec<u8>, Fault> {
        Some(self.app.phone().link_read(self.id, wait.as_millis() as u64)).filter(|b| !b.is_empty()).ok_or(Fault::Lost)
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        self.app.phone().link_close(self.id);
    }
}

struct Phone {
    app: AppHandle,
    give: Vec<String>,
    over: Vec<Event>,
}
impl Phone {
    fn with<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, taccare_store::Error>) -> Result<T, Fault> {
        f(&mut relock(&self.app.state::<App>().store)).map_err(|e| Fault::Store(e.to_string()))
    }
    fn who(&self) -> Author {
        self.with(|s| s.get::<Profile>("profile")).ok().flatten().unwrap_or_default().author()
    }
}
impl Shelf for Phone {
    fn me(&self) -> (Author, String) {
        (self.who(), self.app.state::<App>().device.clone())
    }
    fn records(&mut self, to: &Author) -> Result<Vec<Vec<Event>>, Fault> {
        let (me, device) = self.me();
        let t = now();
        self.over = self.give.iter().map(|c| Event { id: uuid::Uuid::new_v4().to_string(), casualty: c.clone(), at: t, recorded: t, author: me.clone(), device: device.clone(), method: Method::Handoff, confirmed: true, check: None, body: Body::Handover { from: me.clone(), to: to.clone() } }).collect();
        self.give.iter().map(|c| {
            let mut v = self.with(|s| s.events(c))?;
            v.extend(self.over.iter().filter(|e| &e.casualty == c).cloned());
            Ok(v)
        }).collect()
    }
    fn handed(&mut self, _: &Author) -> Result<(), Fault> {
        let o = std::mem::take(&mut self.over);
        self.with(|s| o.iter().try_for_each(|e| s.append(std::slice::from_ref(e), false).map(|_| ())))
    }
    fn photos(&mut self) -> Result<Vec<PhotoRef>, Fault> {
        let mut v = vec![];
        for c in &self.give {
            let ev = self.with(|s| s.events(c))?;
            let dead = taccare_core::card::voided(&ev);
            v.extend(ev.iter().filter(|e| !dead.contains(e.id.as_str())).filter_map(|e| if let Body::Photo { photo } = &e.body { Some(PhotoRef { casualty: c.clone(), id: photo.clone() }) } else { None }));
        }
        Ok(v)
    }
    fn photo(&mut self, id: &str) -> Result<(Vec<u8>, Vec<u8>), Fault> {
        self.with(|s| Ok((s.photo(id, false)?, s.photo(id, true)?)))
    }
    fn has_photo(&mut self, id: &str) -> bool {
        self.with(|s| s.photo(id, false)).is_ok()
    }
    fn save(&mut self, records: &[Vec<Event>]) -> Result<Vec<Vec<Event>>, Fault> {
        records.iter().map(|r| self.with(|s| { s.merge(r, false)?; s.events(&r[0].casualty) })).collect()
    }
    fn save_photo(&mut self, at: &PhotoRef, jpeg: &[u8], thumb: &[u8]) -> Result<(), Fault> {
        self.with(|s| s.add_photo(&at.casualty, &at.id, now(), jpeg, thumb))
    }
}

fn words(s: &Stage) -> String {
    match s {
        Stage::Met(_) => "Sending the record".into(),
        Stage::Records(_) => "Record received. Photos next.".into(),
        Stage::Photo(n, of) => format!("Photo {n} of {of}"),
        Stage::Done => "Has everything".into(),
    }
}
fn begin(app: &AppHandle) -> u64 {
    app.phone().link_stop();
    app.state::<App>().link.run.fetch_add(1, Ordering::SeqCst) + 1
}
fn live(app: &AppHandle, run: u64) -> bool {
    app.state::<App>().link.run.load(Ordering::SeqCst) == run
}
fn quiet(app: &AppHandle) -> Res<()> {
    if app.state::<App>().quiet.load(Ordering::SeqCst) { Err("Radio silence is on, so Bluetooth stays off. Use the QR-only tab, or turn it off in Settings, Sync.".into()) } else { Ok(()) }
}

/// Show an offer for these casualties until `link_stop`.
#[tauri::command]
pub async fn give_start(app: AppHandle, casualties: Vec<String>) -> Res<()> {
    quiet(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let run = begin(&app);
        let set = |g: Giving| *relock(&app.state::<App>().link.giving) = g;
        set(Giving { state: "starting".into(), ..Default::default() });
        let (state, nfc) = app.phone().link_ready();
        if !live(&app, run) {
            return;
        }
        if state != "ready" {
            return set(Giving { state, ..Default::default() });
        }
        let mut offer = Offer::new();
        match app.phone().link_host(offer.beacon.tag, offer.beacon.number) {
            Ok(psm) => offer.beacon.psm = psm,
            Err(e) => return set(Giving { state: "failed".into(), error: Some(say(e)), ..Default::default() }),
        }
        let ticket = offer.ticket();
        app.phone().link_offer(&ticket);
        set(Giving { state: "ready".into(), name: offer.beacon.name(), code: offer.code().into(), ticket, nfc, ..Default::default() });
        let offer = Arc::new(Mutex::new(offer));
        std::thread::spawn(move || {
            while live(&app, run) {
                let Some(id) = app.phone().link_knock(700) else { continue };
                let (app, offer, give_ids) = (app.clone(), offer.clone(), casualties.clone());
                // Each phone gets its own thread, so several can receive at once.
                std::thread::spawn(move || one_taker(app, run, offer, give_ids, id));
            }
        });
    })
    .await
    .map_err(|_| "Try again.".to_string())
}

fn one_taker(app: AppHandle, run: u64, offer: Arc<Mutex<Offer>>, casualties: Vec<String>, id: i64) {
    let mut wire = Pipe { app: app.clone(), id };
    let keys = relock(&offer).keys();
    let mut shelf = Phone { app: app.clone(), give: casualties, over: vec![] };
    let mut row = None::<usize>;
    let mut name = String::new();
    let show = |row: &mut Option<usize>, t: Taker| {
        let st = app.state::<App>();
        let mut g = relock(&st.link.giving);
        if !live(&app, run) {
            return;
        }
        // Someone got in, so the last wrong code no longer matters.
        g.error = None;
        match *row {
            Some(i) => { if let Some(x) = g.takers.get_mut(i) { *x = t } }
            None => { g.takers.push(t); *row = Some(g.takers.len() - 1); }
        }
    };
    let r = give(&mut wire, &keys, &mut shelf, |s| {
        if let Stage::Met(w) = &s {
            name = w.called();
        }
        show(&mut row, Taker { name: name.clone(), words: words(&s), done: s == Stage::Done, failed: false });
    });
    match r {
        Ok(_) => {}
        Err(Fault::Wrong) => {
            let mut o = relock(&offer);
            let changed = o.missed();
            let st = app.state::<App>();
            let mut g = relock(&st.link.giving);
            if live(&app, run) {
                g.code = o.code().into();
                g.error = Some(if changed { "Three wrong codes. Here is a new one.".into() } else { "Someone typed a wrong code.".into() });
            }
        }
        // A link that drops before anyone was met is not worth a line on the screen.
        Err(f) if row.is_some() => show(&mut row, Taker { name, words: f.words(), done: false, failed: true }),
        Err(_) => {}
    }
}

#[tauri::command]
pub fn give_state(app: AppHandle) -> Giving {
    relock(&app.state::<App>().link.giving).clone()
}

/// Look for phones that are handing off, until `link_stop`.
#[tauri::command]
pub async fn take_start(app: AppHandle) -> Res<()> {
    quiet(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let run = begin(&app);
        let set = |t: Taking| *relock(&app.state::<App>().link.taking) = t;
        set(Taking { state: "starting".into(), ..Default::default() });
        let (state, nfc) = app.phone().link_ready();
        if !live(&app, run) {
            return;
        }
        if state != "ready" {
            return set(Taking { state, ..Default::default() });
        }
        if let Err(e) = app.phone().link_find() {
            return set(Taking { state: "failed".into(), error: Some(say(e)), ..Default::default() });
        }
        set(Taking { state: "ready".into(), nfc, ..Default::default() });
        std::thread::spawn(move || {
            while live(&app, run) {
                let (found, tapped) = app.phone().link_found();
                let busy = {
                    let st = app.state::<App>();
                    let mut t = relock(&st.link.taking);
                    if t.busy.is_none() {
                        t.near = found.iter().filter_map(|h| beacon(h)).map(|b| (b.tag, b.name())).collect();
                    }
                    t.busy.is_some() || !t.done.is_empty()
                };
                if let Some((b, p)) = tapped.filter(|_| !busy).and_then(|t| read_ticket(&t)) {
                    start_take(&app, run, b, p);
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        });
    })
    .await
    .map_err(|_| "Try again.".to_string())
}

fn beacon(hex: &str) -> Option<Beacon> {
    let b: Option<Vec<u8>> = (0..8).map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    Beacon::read(&b?)
}

/// Take from a phone: `ticket` from its QR code, or `tag` from the list and the `code` on its screen.
#[tauri::command]
pub async fn take_join(app: AppHandle, ticket: Option<String>, tag: Option<u32>, code: Option<String>) -> Res<()> {
    let run = app.state::<App>().link.run.load(Ordering::SeqCst);
    let (b, p) = match (ticket, tag, code) {
        (Some(t), ..) => read_ticket(&t).ok_or("That is not a TacCare hand-off code.")?,
        (_, Some(tag), Some(c)) => (Beacon { tag, ..Default::default() }, Pass::Code(Zeroizing::new(c.chars().filter(char::is_ascii_digit).collect()))),
        _ => return Err("Scan the code, or pick a phone.".into()),
    };
    start_take(&app, run, b, p);
    Ok(())
}

fn start_take(app: &AppHandle, run: u64, b: Beacon, p: Pass) {
    {
        let st = app.state::<App>();
        let mut t = relock(&st.link.taking);
        if t.busy.is_some() || !t.done.is_empty() || !live(app, run) {
            return;
        }
        (t.busy, t.error) = (Some("Connecting".into()), None);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let r = join(&app, run, &b, &p);
        let st = app.state::<App>();
        {
            let mut t = relock(&st.link.taking);
            if !live(&app, run) {
                return;
            }
            t.busy = None;
            match &r {
                Ok(ids) => t.done = ids.clone(),
                Err(f) => t.error = Some(f.clone()),
            }
        }
        // Joining stops the search. Look again, so that a second try needs no new screen.
        if r.is_err() {
            let _ = app.phone().link_find();
        }
    });
}

fn join(app: &AppHandle, run: u64, b: &Beacon, p: &Pass) -> Res<Vec<String>> {
    // A code can be scanned before the radio has heard that phone.
    let t0 = Instant::now();
    let id = loop {
        if !live(app, run) {
            return Err("Stopped.".into());
        }
        if app.phone().link_found().0.iter().filter_map(|h| beacon(h)).any(|x| x.tag == b.tag) {
            break app.phone().link_join(b.tag).map_err(say)?;
        }
        if t0.elapsed() > Duration::from_secs(12) {
            return Err("That phone is not answering. Hold them close, and keep its hand-off screen open.".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let mut wire = Pipe { app: app.clone(), id };
    let mut shelf = Phone { app: app.clone(), give: vec![], over: vec![] };
    take(&mut wire, b, p, &mut shelf, |s| {
        let w = match &s {
            Stage::Met(w) => format!("Receiving from {}", w.called()),
            Stage::Records(_) => "Record saved. Photos next.".into(),
            s => words(s),
        };
        if live(app, run) {
            relock(&app.state::<App>().link.taking).busy = Some(w);
        }
    })
    .map_err(|f| f.words())
}

#[tauri::command]
pub fn take_state(app: AppHandle) -> Taking {
    relock(&app.state::<App>().link.taking).clone()
}

/// Turn the radio off. Anything unfinished stops.
#[tauri::command]
pub async fn link_stop(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        begin(&app);
        let st = app.state::<App>();
        *relock(&st.link.giving) = Giving::default();
        *relock(&st.link.taking) = Taking::default();
    })
    .await;
}
