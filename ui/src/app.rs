//! Screen state, and the one path every entry takes to disk.
use crate::{backend::call, native};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use taccare_core::api::*;
use taccare_core::body::{Region, View};
use taccare_core::timers::clock;
use taccare_core::voice::Heard;
use taccare_core::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gate {
    Loading,
    Setup,
    Locked,
    Open,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Card,
    Body,
    Talk,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Sheet {
    Region(Region, View),
    Step(Step),
    Entry(String),
    Vitals,
    Meds(Option<MedClass>),
    Fluids(bool),
    Side(Proc),
    Identity,
    Scan,
    Camera,
    Photo(String),
    Timeline,
    Handoff,
    Receive,
    Roster,
    Settings,
    Menu,
    Mechanism(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub text: String,
    pub ids: Vec<String>,
    pub until: Ms,
    pub ask_avpu: bool,
}

#[derive(Clone, Copy)]
pub struct App {
    pub gate: RwSignal<Gate>,
    pub boot: RwSignal<Boot>,
    pub prefs: RwSignal<Prefs>,
    pub profile: RwSignal<Profile>,
    pub recs: RwSignal<Vec<Rec>>,
    pub cur: RwSignal<Option<String>>,
    pub card: Memo<Card>,
    pub mode: RwSignal<Mode>,
    pub fire: RwSignal<bool>,
    pub sheet: RwSignal<Option<Sheet>>,
    pub toast: RwSignal<Option<Toast>>,
    pub error: RwSignal<Option<String>>,
    pub rosters: RwSignal<Vec<RosterSet>>,
    pub now: RwSignal<Ms>,
    pub heard: RwSignal<Option<Heard>>,
    pub heard_text: RwSignal<String>,
    pub mic: RwSignal<Mic>,
    pub level: RwSignal<f64>,
    pub sync: RwSignal<SyncReport>,
    pub syncing: RwSignal<bool>,
    pub last_touch: StoredValue<Ms>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mic {
    Off,
    Starting,
    On,
    Working,
}

pub fn now_ms() -> Ms {
    js_sys::Date::now() as Ms
}
pub fn app() -> App {
    expect_context::<App>()
}
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl App {
    pub fn new() -> App {
        let recs = RwSignal::new(Vec::<Rec>::new());
        let cur = RwSignal::new(None::<String>);
        let card = Memo::new(move |_| {
            let id = cur.get();
            recs.with(|r| {
                r.iter().find(|r| Some(&r.id) == id.as_ref()).map(|r| {
                    let mut c = Card::build(&r.events);
                    c.number = r.number;
                    c
                })
            })
            .unwrap_or_default()
        });
        App {
            gate: RwSignal::new(Gate::Loading),
            boot: RwSignal::new(Boot::default()),
            prefs: RwSignal::new(Prefs::default()),
            profile: RwSignal::new(Profile::default()),
            recs,
            cur,
            card,
            mode: RwSignal::new(Mode::Card),
            fire: RwSignal::new(false),
            sheet: RwSignal::new(None),
            toast: RwSignal::new(None),
            error: RwSignal::new(None),
            rosters: RwSignal::new(Vec::new()),
            now: RwSignal::new(now_ms()),
            heard: RwSignal::new(None),
            heard_text: RwSignal::new(String::new()),
            mic: RwSignal::new(Mic::Off),
            level: RwSignal::new(0.0),
            sync: RwSignal::new(SyncReport::default()),
            syncing: RwSignal::new(false),
            last_touch: StoredValue::new(now_ms()),
        }
    }

    pub fn offset(&self) -> Option<i32> {
        if self.prefs.with(|p| p.zulu) { None } else { Some(native::tz_offset()) }
    }
    pub fn time(&self, ms: Ms) -> String {
        clock(ms, self.offset())
    }

    pub async fn start(self) {
        match call::<Boot>("boot", json!({})).await {
            Ok(b) => {
                native::set_theme(&b.prefs.theme);
                self.prefs.set(b.prefs.clone());
                let state = b.state.clone();
                self.boot.set(b);
                match state.as_str() {
                    "setup" => self.gate.set(Gate::Setup),
                    "open" => self.enter().await,
                    _ => {
                        self.gate.set(Gate::Locked);
                        self.reload().await;
                    }
                }
            }
            Err(e) => self.error.set(Some(e)),
        }
    }

    /// After unlock: profile, roster and every record.
    pub async fn enter(self) {
        if let Ok(Some(p)) = call::<Option<Profile>>("secret_get", json!({"k": "profile"})).await {
            self.profile.set(p);
        }
        if let Ok(Some(r)) = call::<Option<Vec<RosterSet>>>("secret_get", json!({"k": "roster"})).await {
            let now = now_ms();
            let live: Vec<RosterSet> = r.iter().filter(|r| r.expires > now).cloned().collect();
            if live.len() != r.len() {
                self.save_rosters(live.clone());
            }
            self.rosters.set(live);
        }
        self.reload().await;
        self.mode.set(match self.prefs.with_untracked(|p| p.mode.clone()).as_str() {
            "body" => Mode::Body,
            "talk" => Mode::Talk,
            _ => Mode::Card,
        });
        self.last_touch.set_value(now_ms());
        self.claim();
        self.gate.set(Gate::Open);
    }

    /// Put the owner's name on anything recorded while locked.
    fn claim(self) {
        let me = self.profile.with_untracked(|p| p.author());
        let mine = self.boot.with_untracked(|b| b.device.clone());
        let open: Vec<String> = self.recs.with_untracked(|r| r.iter().filter(|r| r.events.iter().any(|e| !e.author.verified && e.device == mine) && !r.events.iter().any(|e| matches!(e.body, Body::Claim { .. }))).map(|r| r.id.clone()).collect());
        for c in open {
            self.push(vec![self.event_for(&c, now_ms(), Method::Tap, true, Body::Claim { by: me.clone() })]);
        }
    }

    pub async fn reload(self) {
        match call::<Vec<Rec>>("casualties", json!({})).await {
            Ok(mut r) => {
                r.sort_by_key(|r| r.number);
                let keep = self.cur.get_untracked().filter(|c| r.iter().any(|x| &x.id == c));
                let pick = keep.or_else(|| r.iter().rev().find(|r| !Card::build(&r.events).closed).map(|r| r.id.clone()));
                self.recs.set(r);
                self.cur.set(pick);
            }
            Err(e) => self.error.set(Some(e)),
        }
    }

    pub fn author(&self) -> Author {
        if self.gate.get_untracked() == Gate::Open { self.profile.with_untracked(|p| p.author()) } else { Author { name: "Device owner".into(), role: "role not verified".into(), ..Default::default() } }
    }

    fn event_for(&self, casualty: &str, at: Ms, method: Method, confirmed: bool, body: Body) -> Event {
        Event { id: new_id(), casualty: casualty.into(), at, recorded: now_ms(), author: self.author(), device: self.boot.with_untracked(|b| b.device.clone()), method, confirmed, check: None, body }
    }
    pub fn event(&self, at: Ms, method: Method, confirmed: bool, body: Body) -> Option<Event> {
        self.cur.get_untracked().map(|c| self.event_for(&c, at, method, confirmed, body))
    }

    /// Show entries at once, then save them. A failed save is never silent.
    pub fn push(self, events: Vec<Event>) {
        self.recs.update(|recs| {
            for e in &events {
                if let Some(r) = recs.iter_mut().find(|r| r.id == e.casualty) {
                    r.events.push(e.clone());
                }
            }
        });
        spawn_local(async move {
            for wait in [0, 200, 1000] {
                if wait > 0 {
                    sleep(wait).await;
                }
                match call::<()>("append", json!({"events": events})).await {
                    Ok(()) => return,
                    Err(e) => self.error.set(Some(format!("Not saved: {e} Trying again."))),
                }
            }
            self.error.set(Some("The last entry is on screen but not saved. Write it on the paper card.".into()));
        });
    }

    /// The normal path: record now, confirm by touch, offer undo.
    pub fn record(self, body: Body) {
        self.record_all(vec![(None, body)], Method::Tap, true);
    }

    pub fn record_all(self, items: Vec<(Option<Ms>, Body)>, method: Method, confirmed: bool) {
        self.record_checked(items.into_iter().map(|(at, b)| (at, b, None)).collect(), method, confirmed)
    }

    /// Like `record_all`, with something to look at before each entry is accepted.
    pub fn record_checked(self, items: Vec<(Option<Ms>, Body, Option<String>)>, method: Method, confirmed: bool) {
        let first = items.iter().any(|(_, b, _)| matches!(b, Body::Tq { .. }));
        let run = move |items: Vec<(Option<Ms>, Body, Option<String>)>| {
            let now = now_ms();
            let ev: Vec<Event> = items.into_iter().filter_map(|(at, b, check)| self.event(at.unwrap_or(now), method, confirmed, b).map(|e| Event { check, ..e })).collect();
            if ev.is_empty() {
                return;
            }
            let text = if ev.len() == 1 { format!("{} {}", handoff::describe(&ev[0].body), self.time(ev[0].at)) } else { format!("{} entries", ev.len()) };
            let ket = ev.iter().any(|e| matches!(&e.body, Body::Med { name, .. } if name.to_lowercase().contains("ketamine")));
            let ids = ev.iter().map(|e| e.id.clone()).collect();
            self.push(ev);
            let ask = ket && !self.card.with_untracked(|c| c.vitals.iter().any(|v| v.2.avpu.is_some()));
            self.toast.set(Some(Toast { text, ids, until: now + 10_000, ask_avpu: ask }));
        };
        native::buzz(if first { 60 } else { 20 });
        if self.cur.get_untracked().is_some() {
            run(items);
        } else {
            // Nothing is required first: an entry with no casualty starts one.
            spawn_local(async move {
                if self.start_casualty().await {
                    run(items);
                }
            });
        }
    }

    pub async fn start_casualty(self) -> bool {
        match call::<Rec>("new_casualty", json!({"author": self.author()})).await {
            Ok(r) => {
                let id = r.id.clone();
                self.recs.update(|v| v.push(r));
                self.cur.set(Some(id));
                true
            }
            Err(e) => {
                self.error.set(Some(e));
                false
            }
        }
    }
    pub fn next_casualty(self) {
        native::buzz(40);
        spawn_local(async move {
            self.start_casualty().await;
            self.toast.set(None);
            self.heard.set(None);
        });
    }

    pub fn void(self, ids: Vec<String>) {
        let ev = ids.into_iter().filter_map(|target| self.event(now_ms(), Method::Tap, true, Body::Void { target })).collect();
        self.push(ev);
        native::buzz(20);
        self.toast.set(None);
    }

    pub fn find(&self, id: &str) -> Option<Event> {
        self.recs.with(|r| r.iter().flat_map(|r| &r.events).find(|e| e.id == id).cloned())
    }

    /// A correction is a new entry that replaces the old one.
    pub fn replace(self, id: &str, at: Option<Ms>, body: Option<Body>) -> Option<String> {
        let old = self.find(id)?;
        let mut new = old.clone();
        new.id = new_id();
        new.recorded = now_ms();
        new.author = self.author();
        new.confirmed = true;
        new.at = at.unwrap_or(old.at);
        new.body = body.unwrap_or(old.body);
        let gone = self.event_for(&old.casualty, now_ms(), Method::Tap, true, Body::Void { target: old.id });
        let nid = new.id.clone();
        self.push(vec![gone, new]);
        Some(nid)
    }

    /// Move the entries in the undo bar earlier by some minutes.
    pub fn earlier(self, min: i64) {
        let Some(mut t) = self.toast.get_untracked() else { return };
        native::buzz(15);
        t.ids = t.ids.iter().filter_map(|id| self.replace(id, Some(self.find(id)?.at - min * 60_000), None)).collect();
        if let Some(e) = t.ids.first().and_then(|i| self.find(i)) {
            t.text = format!("{} {}", handoff::describe(&e.body), self.time(e.at));
        }
        t.until = now_ms() + 10_000;
        self.toast.set(Some(t));
    }

    pub fn set_prefs(self, f: impl FnOnce(&mut Prefs)) {
        self.prefs.update(f);
        let p = self.prefs.get_untracked();
        native::set_theme(&p.theme);
        self.send("prefs_put", json!({"prefs": p}));
    }
    pub fn send(self, cmd: &'static str, args: serde_json::Value) {
        spawn_local(async move {
            if let Err(e) = call::<serde_json::Value>(cmd, args).await {
                self.error.set(Some(e));
            }
        });
    }
    pub fn save_rosters(self, r: Vec<RosterSet>) {
        self.rosters.set(r.clone());
        self.send("secret_put", json!({"k": "roster", "v": r}));
    }

    pub fn lock(self) {
        spawn_local(async move {
            let _ = call::<()>("lock", json!({})).await;
            self.recs.set(Vec::new());
            self.cur.set(None);
            self.rosters.set(Vec::new());
            self.profile.set(Profile::default());
            self.heard.set(None);
            self.sheet.set(None);
            self.toast.set(None);
            self.fire.set(false);
            self.gate.set(Gate::Locked);
        });
    }

    pub fn wipe(self) {
        native::buzz(200);
        self.recs.set(Vec::new());
        self.cur.set(None);
        self.rosters.set(Vec::new());
        self.profile.set(Profile::default());
        self.sheet.set(None);
        self.toast.set(None);
        self.heard.set(None);
        self.fire.set(false);
        self.gate.set(Gate::Loading);
        spawn_local(async move {
            let _ = call::<()>("wipe", json!({})).await;
            self.start().await;
        });
    }

    pub fn sync_now(self, quiet: bool) {
        if self.syncing.get_untracked() {
            return;
        }
        self.syncing.set(true);
        spawn_local(async move {
            match call::<SyncReport>("sync_now", json!({})).await {
                Ok(r) => {
                    if r.received > 0 {
                        self.reload().await;
                    }
                    self.sync.set(r);
                }
                Err(e) if !quiet => self.sync.set(SyncReport { message: e, ..Default::default() }),
                Err(_) => {}
            }
            self.syncing.set(false);
        });
    }
}

pub async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |ok, _| {
        let _ = web_sys::window().unwrap().set_timeout_with_callback_and_timeout_and_arguments_0(&ok, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(p).await;
}
