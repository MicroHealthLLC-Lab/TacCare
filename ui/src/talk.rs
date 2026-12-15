//! Dictation: hold the microphone, speak, let go.
use crate::{app::*, backend::call, icon, native};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use taccare_core::body::Side;
use taccare_core::timers::resolve_hhmm;
use taccare_core::voice::{self, Command, Need};
use taccare_core::*;
use wasm_bindgen::prelude::*;

pub fn start(a: App) {
    if a.mic.get_untracked() != Mic::Off {
        return;
    }
    a.mic.set(Mic::Starting);
    native::buzz(20);
    spawn_local(async move {
        let f = Closure::<dyn Fn(f64)>::new(move |l| a.level.set(l));
        let r = native::mic_start(f.as_ref().unchecked_ref()).await;
        f.forget();
        match r {
            Ok(()) if a.mic.get_untracked() == Mic::Starting => a.mic.set(Mic::On),
            Ok(()) => {
                native::mic_cancel();
            }
            Err(_) => {
                a.mic.set(Mic::Off);
                a.error.set(Some("The microphone is blocked. Allow it for TacCare in the phone's settings.".into()));
            }
        }
    });
}

pub fn stop(a: App) {
    if a.mic.get_untracked() == Mic::Starting {
        a.mic.set(Mic::Off);
        return;
    }
    if a.mic.get_untracked() != Mic::On {
        return;
    }
    let pcm = native::mic_stop();
    a.mic.set(Mic::Working);
    a.level.set(0.0);
    spawn_local(async move {
        match call::<String>("transcribe", json!({"pcm": pcm})).await {
            Ok(t) if t.trim().is_empty() => a.toast.set(Some(Toast { text: "Nothing heard. Hold the button while you speak.".into(), ids: vec![], until: now_ms() + 5000, ask_avpu: false })),
            Ok(t) => apply(a, &t),
            Err(e) => a.error.set(Some(e)),
        }
        a.mic.set(Mic::Off);
    });
}

/// Fill the card from a transcript. Everything stays marked until a person confirms it.
pub fn apply(a: App, text: &str) {
    let h = voice::parse(text);
    a.heard_text.set(text.trim().to_string());
    match h.command {
        Some(Command::NextCasualty) => return a.next_casualty(),
        Some(Command::Casualty(n)) => {
            if let Some(id) = a.recs.with_untracked(|r| r.iter().find(|r| r.number == n).map(|r| r.id.clone())) {
                a.cur.set(Some(id));
            }
            return;
        }
        Some(Command::ScratchThat) => {
            let ids = a.recs.with_untracked(|r| {
                let Some(r) = r.iter().find(|r| Some(&r.id) == a.cur.get_untracked().as_ref()) else { return vec![] };
                let dead = card::voided(&r.events);
                let last = r.events.iter().filter(|e| e.method == Method::Voice && !dead.contains(e.id.as_str())).map(|e| e.recorded).max();
                r.events.iter().filter(|e| e.method == Method::Voice && Some(e.recorded / 1000) == last.map(|l| l / 1000) && !dead.contains(e.id.as_str())).map(|e| e.id.clone()).collect::<Vec<_>>()
            });
            if !ids.is_empty() {
                a.void(ids);
            }
            return;
        }
        None => {}
    }
    let now = now_ms();
    let when = |h: Option<u16>| h.map(|h| resolve_hhmm(h, now, a.offset().unwrap_or(0)));
    let (ask, ready): (Vec<_>, Vec<_>) = h.items.into_iter().partition(|i| i.need.is_some());
    let mut items: Vec<_> = ready.into_iter().map(|i| (when(i.hhmm), i.body, i.warn)).collect();
    items.extend(h.notes.into_iter().map(|text| (None, Body::Note { text }, None)));
    if !items.is_empty() {
        a.record_checked(items, Method::Voice, false);
    }
    a.heard.set((!ask.is_empty()).then(|| voice::Heard { items: ask, ..Default::default() }));
    if a.gate.get_untracked() == Gate::Open && !a.fire.get_untracked() {
        a.mode.set(Mode::Talk);
    }
}

#[component]
pub fn MicButton() -> impl IntoView {
    let a = app();
    let down = StoredValue::new(0i64);
    view! {
        <button class="round mic" class:live=move || a.mic.get() == Mic::On class:busy=move || matches!(a.mic.get(), Mic::Working | Mic::Starting)
            style:--level=move || format!("{:.2}", a.level.get())
            aria-label="Hold to talk, or tap to start and tap to stop"
            on:contextmenu=move |e| e.prevent_default()
            on:pointerdown=move |e| {
                e.prevent_default();
                if a.mic.get_untracked() == Mic::On { down.set_value(0); stop(a); } else { down.set_value(now_ms()); start(a); }
            }
            on:pointerup=move |_| { let t = down.get_value(); if t > 0 && now_ms() - t > 400 { stop(a); } }
            on:pointercancel=move |_| { if down.get_value() > 0 { stop(a) } }>
            {icon("mic")}
        </button>
    }
}

/// Everything dictated or suggested that nobody has confirmed yet.
fn waiting(a: App) -> Vec<Event> {
    a.recs.with(|r| {
        let Some(r) = r.iter().find(|r| Some(&r.id) == a.cur.get().as_ref()) else { return vec![] };
        let (dead, ok) = (card::voided(&r.events), card::confirmed_later(&r.events));
        r.events.iter().filter(|e| !e.confirmed && !dead.contains(e.id.as_str()) && !ok.contains(e.id.as_str())).cloned().collect()
    })
}

/// Side, dose and time are the dangerous errors, so they are shown largest.
fn parts(a: App, e: &Event) -> (String, String, String) {
    let ago = (e.recorded - e.at) / 3_600_000;
    // "1432" spoken at 1316 means yesterday. Say so, because it may be a slip.
    let t = if ago >= 12 { format!("{} {ago} h ago", a.time(e.at)) } else { a.time(e.at) };
    match &e.body {
        Body::Tq { limb, action, .. } => (if *action == TqAction::Applied { "Tourniquet".into() } else { format!("Tourniquet {}", action.label().to_lowercase()) }, limb.words().into(), t),
        Body::Med { name, dose, unit, route, .. } => (name.clone(), dose.as_ref().map_or("no dose".into(), |d| [Some(d.clone()), unit.clone(), route.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ")), t),
        Body::Wound { region, kind, .. } => (kind.clone().unwrap_or_default(), region.words().into(), String::new()),
        Body::Proc { proc, region, side, .. } => (proc.label().into(), region.map(|r| r.words()).or(side.map(|s| s.word())).unwrap_or("").into(), t),
        b => (handoff::describe(b), String::new(), String::new()),
    }
}

#[component]
pub fn TalkView() -> impl IntoView {
    let a = app();
    let typed = RwSignal::new(String::new());
    view! {
        <div class="talk">
            <div class="heard" aria-live="polite">
                {move || match a.mic.get() {
                    Mic::Starting | Mic::On => "Listening".to_string(),
                    Mic::Working => "Writing it down".to_string(),
                    Mic::Off if a.heard_text.with(|t| t.is_empty()) => "Hold the microphone and talk. For example: tourniquet right leg fourteen thirty-two, ketamine fifty IN.".to_string(),
                    Mic::Off => format!("\u{201c}{}\u{201d}", a.heard_text.get()),
                }}
            </div>
            {move || a.heard.get().map(|h| h.items.into_iter().enumerate().map(|(n, item)| {
                let pick = { let item = item.clone(); move |s: Side| {
                    let mut i = item.clone();
                    voice::set_side(&mut i, s);
                    let at = i.hhmm.map(|h| resolve_hhmm(h, now_ms(), a.offset().unwrap_or(0)));
                    // The side came from a tap, so this one is confirmed.
                    a.record_all(vec![(at, i.body)], Method::Voice, true);
                    a.heard.update(|h| if let Some(x) = h { x.items.remove(n); if x.items.is_empty() { *h = None; } });
                } };
                let (l, r) = (pick.clone(), pick);
                view! { <div class="ask"><p>{match item.need { Some(Need::Side) | None => "Which side? " }}<b>{item.heard.clone()}</b></p>
                    <div class="grid2"><button class="act" on:click=move |_| r(Side::R)>"Right"</button><button class="act" on:click=move |_| l(Side::L)>"Left"</button></div></div> }
            }).collect_view())}
            <div class="unsure-list">
                {move || waiting(a).into_iter().map(|e| {
                    let (what, big, t) = parts(a, &e);
                    let (open, gone) = (e.id.clone(), e.id.clone());
                    view! { <div class="unsure-row">
                        <button class="main" on:click=move |_| a.sheet.set(Some(Sheet::Entry(open.clone())))><span>{what}</span><b>{big}</b><i>{t}</i>{e.check.clone().map(|c| view! { <em>{c}</em> })}</button>
                        <button class="x" aria-label="Remove" on:click=move |_| a.void(vec![gone.clone()])>{icon("close")}</button>
                    </div> }
                }).collect_view()}
            </div>
            {move || (!waiting(a).is_empty()).then(|| view! {
                <button class="confirm" on:click=move |_| {
                    let ev = waiting(a).into_iter().filter_map(|e| a.event(now_ms(), Method::Tap, true, Body::Confirm { target: e.id })).collect();
                    a.push(ev); native::buzz(40); a.toast.set(None); a.heard_text.set(String::new());
                }>"Confirm all"</button>
            })}
            <form class="typed" on:submit=move |e| { e.prevent_default(); let t = typed.get_untracked(); if !t.trim().is_empty() { apply(a, &t); typed.set(String::new()); } }>
                <input type="text" placeholder="Or type it" aria-label="Type what happened" prop:value=move || typed.get() on:input=move |e| typed.set(event_target_value(&e))/>
                <button type="submit">"Add"</button>
            </form>
        </div>
    }
}
