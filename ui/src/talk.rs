//! Dictation: hold the microphone, speak, let go.
use crate::{app::*, backend::call, icon, native};
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use leptos::task::spawn_local;
use serde_json::json;
use taccare_core::api::Said;
use crate::figure::Figure;
use taccare_core::body::{Side, View};
use std::sync::atomic::{AtomicU32, Ordering};
use taccare_core::spoken::{self, Say};
use taccare_core::voice::{self, Command, Need};
use taccare_core::*;
use wasm_bindgen::prelude::*;

pub fn start(a: App) {
    if a.mic.get_untracked() != Mic::Off || a.saying.get_untracked().is_some() {
        return;
    }
    if a.mode.get_untracked() == Mode::Chat {
        crate::chat::hush(a);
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

async fn heard() -> Result<Said, String> {
    let pcm = native::mic_stop().await.ok().and_then(|v| v.as_string()).unwrap_or_default();
    call::<Said>("transcribe", json!({"pcm": pcm})).await
}
async fn heard_in_chat(a: App) -> Result<Said, String> {
    let pcm = native::mic_stop().await.ok().and_then(|v| v.as_string()).unwrap_or_default();
    call::<Said>("transcribe", json!({"pcm": pcm, "expect": crate::chat::expect(a)})).await
}

pub fn stop(a: App) {
    if a.mic.get_untracked() == Mic::Starting {
        a.mic.set(Mic::Off);
        return;
    }
    if a.mic.get_untracked() != Mic::On {
        return;
    }
    a.mic.set(Mic::Working);
    a.level.set(0.0);
    a.unsure.set(None);
    let chat = a.mode.get_untracked() == Mode::Chat && a.gate.get_untracked() == Gate::Open && !a.fire.get_untracked() && a.cur.get_untracked().is_some();
    spawn_local(async move {
        match if chat { heard_in_chat(a).await } else { heard().await } {
            Ok(t) if t.text.trim().is_empty() => a.toast.set(Some(Toast { text: "Nothing heard. Hold the button while you speak.".into(), ids: vec![], until: now_ms() + 5000, ask_avpu: false })),
            Ok(t) if chat => crate::chat::from_button(a, t),
            Ok(t) if !t.sure => {
                native::buzz(90);
                a.heard_text.set(String::new());
                a.unsure.set(Some(t.text));
                if a.gate.get_untracked() == Gate::Open && !a.fire.get_untracked() { a.mode.set(Mode::Talk) } else { a.toast.set(Some(Toast { text: "Not clear. Say it again, closer to the phone.".into(), ids: vec![], until: now_ms() + 6000, ask_avpu: false })) }
            }
            Ok(t) => apply(a, &t.text),
            Err(e) => a.error.set(Some(e)),
        }
        a.mic.set(Mic::Off);
    });
}

/// A microphone inside a text box. Tap and speak: it stops by itself at a pause.
#[component]
pub fn Dictate(kind: Say, put: Callback<String>) -> impl IntoView {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let a = app();
    let me = NEXT.fetch_add(1, Ordering::Relaxed);
    let mine = move || a.saying.get().filter(|s| s.0 == me);
    let finish = move || {
        if a.saying.get_untracked() != Some((me, true)) {
            return;
        }
        a.saying.set(Some((me, false)));
        a.level.set(0.0);
        spawn_local(async move {
            match heard().await {
                Ok(t) => {
                    let v = spoken::field(&t.text, kind);
                    if v.is_empty() { a.error.set(Some("Nothing heard. Tap the microphone and try again.".into())) } else { native::buzz(15); put.try_run(v); }
                }
                Err(e) => a.error.set(Some(e)),
            }
            a.saying.set(None);
        });
    };
    let begin = move || {
        if a.saying.get_untracked().is_some() || a.mic.get_untracked() != Mic::Off {
            return;
        }
        a.saying.set(Some((me, true)));
        native::buzz(20);
        let (t0, last, spoke) = (now_ms(), StoredValue::new(now_ms()), StoredValue::new(false));
        spawn_local(async move {
            let f = Closure::<dyn Fn(f64)>::new(move |l: f64| {
                if a.saying.get_untracked() != Some((me, true)) || last.try_get_value().is_none() {
                    return;
                }
                a.level.set(l);
                let now = now_ms();
                if l > 0.05 {
                    last.set_value(now);
                    spoke.set_value(true);
                }
                let quiet = now - last.get_value();
                if (spoke.get_value() && quiet > 1300) || quiet > 7000 || now - t0 > 25_000 {
                    finish();
                }
            });
            let r = native::mic_start(f.as_ref().unchecked_ref()).await;
            f.forget();
            if r.is_err() {
                a.saying.set(None);
                a.error.set(Some("The microphone is blocked. Allow it for TacCare in the phone's settings.".into()));
            }
        });
    };
    // Leaving the screen closes the microphone.
    on_cleanup(move || if a.saying.get_untracked() == Some((me, true)) { native::mic_cancel(); a.saying.set(None); });
    view! {
        <button type="button" class="say" class:live=move || mine().is_some_and(|s| s.1) class:busy=move || mine().is_some_and(|s| !s.1) style:--level=move || format!("{:.2}", if mine().is_some() { a.level.get() } else { 0.0 })
            aria-label=move || match mine() { Some((_, true)) => "Stop listening", Some(_) => "Writing it down", None => "Speak instead of typing" }
            on:click=move |_| if mine().is_some() { finish() } else { begin() }>{icon("mic")}</button>
    }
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
    let (ask, ready): (Vec<_>, Vec<_>) = h.items.into_iter().partition(|i| i.need.is_some());
    let mut items: Vec<_> = ready.into_iter().map(|i| (i.at(now, a.offset().unwrap_or(0)), i.body, i.warn)).collect();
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
    let empty = RwSignal::new(false);
    view! {
        <div class="talk">
            <div class="wave" class:live=move || a.mic.get() == Mic::On class:busy=move || a.mic.get() == Mic::Working class:done=move || a.mic.get() == Mic::Off && !waiting(a).is_empty() style:--level=move || format!("{:.2}", a.level.get()) aria-hidden="true">
                {(0..31).map(|i| { let x = (i as f64 - 15.0) / 15.0; view! { <i style:--k=format!("{:.2}", (1.0 - x * x) * (0.55 + 0.45 * ((i * 7 % 5) as f64 / 4.0)))></i> } }).collect_view()}
            </div>
            {move || (a.mic.get() == Mic::Off && a.unsure.with(Option::is_none) && a.heard_text.with(String::is_empty) && waiting(a).is_empty()).then(|| view! {
                <div class="say-like"><h2>"Hold the microphone and say what you did"</h2>
                    <p>"Tourniquet right leg, fourteen thirty-two"</p><p>"Ketamine fifty, IN"</p><p>"Pulse one-twenty, BP ninety over sixty"</p></div>
            })}
            {move || a.unsure.get().map(|t| { let t2 = t.clone(); view! { <div class="unclear" role="alert"><b>"Not clear enough to fill the card"</b><p>{format!("It sounded like \u{201c}{t}\u{201d}")}</p><p>"Hold the microphone and say it again, closer to the phone."</p><button class="wide plain" on:click=move |_| { a.unsure.set(None); apply(a, &t2) }>"That is right, use it"</button></div> } })}
            <div class="heard" aria-live="polite">
                {move || match a.mic.get() {
                    Mic::Starting | Mic::On => "Listening".to_string(),
                    Mic::Working => "Writing it down".to_string(),
                    Mic::Off if a.heard_text.with(|t| t.is_empty()) => String::new(),
                    Mic::Off => format!("\u{201c}{}\u{201d}", a.heard_text.get()),
                }}
            </div>
            {move || a.heard.get().map(|h| h.items.into_iter().enumerate().map(|(n, item)| {
                let pick = { let item = item.clone(); move |s: Side| {
                    let mut i = item.clone();
                    voice::set_side(&mut i, s);
                    let at = i.at(now_ms(), a.offset().unwrap_or(0));
                    // The side came from a tap, so this one is confirmed.
                    a.record_all(vec![(at, i.body)], Method::Voice, true);
                    a.heard.update(|h| if let Some(x) = h { x.items.remove(n); if x.items.is_empty() { *h = None; } });
                } };
                let (l, r) = (pick.clone(), pick);
                view! { <div class="ask"><p>{match item.need { Some(Need::Side) | None => "Which side? " }}<b>{item.heard.clone()}</b></p>
                    <div class="grid2"><button class="act" on:click=move |_| r(Side::R)>"Right"</button><button class="act" on:click=move |_| l(Side::L)>"Left"</button></div></div> }
            }).collect_view())}
            {move || {
                let row = move |e: Event| {
                    let (what, big, t) = parts(a, &e);
                    let (open, gone) = (e.id.clone(), e.id.clone());
                    view! { <div class="unsure-row">
                        <button class="main" on:click=move |_| a.sheet.set(Some(Sheet::Entry(open.clone())))><span>{what}</span><b>{big}</b><i>{t}</i>{e.check.clone().map(|c| view! { <em>{c}</em> })}</button>
                        <button class="x" aria-label="Remove" on:click=move |_| a.void(vec![gone.clone()])>{icon("close")}</button>
                    </div> }
                };
                let (notes, card): (Vec<_>, Vec<_>) = waiting(a).into_iter().partition(|e| matches!(e.body, Body::Note { .. }));
                // Show the body when something landed on it, so that a wrong side is seen at once.
                let view = card.iter().find_map(|e| match &e.body {
                    Body::Wound { view, .. } | Body::Burn { view, .. } => Some(*view),
                    Body::Tq { .. } | Body::Proc { region: Some(_), .. } => Some(View::Front),
                    _ => None,
                });
                view! {
                    {(!card.is_empty()).then(|| view! {
                        <button class="went" on:click=move |_| { a.side.set(0); a.mode.set(Mode::Card) }><b>"On the card"</b><span>"See the card"</span></button>
                        <div class="landed" class:with-body=view.is_some()>
                            {view.map(|v| view! { <div class="mini"><Figure view=v on_pick=Callback::new(move |_| a.mode.set(Mode::Body))/></div> })}
                            <div class="unsure-list">{card.into_iter().map(row).collect_view()}</div>
                        </div>
                    })}
                    {(!notes.is_empty()).then(|| view! {
                        <button class="went" on:click=move |_| { a.side.set(2); a.mode.set(Mode::Card) }><b>"In Notes"</b><span>"See all notes"</span></button>
                        <div class="unsure-list">{notes.into_iter().map(row).collect_view()}</div>
                    })}
                }
            }}
            {move || (!waiting(a).is_empty()).then(|| view! {
                <button class="confirm" on:click=move |_| {
                    let ev = waiting(a).into_iter().filter_map(|e| a.event(now_ms(), Method::Tap, true, Body::Confirm { target: e.id })).collect();
                    a.push(ev); native::buzz(40); a.toast.set(None); a.heard_text.set(String::new());
                }>"Confirm all"</button>
            })}
            <form class="typed" on:submit=move |e| { e.prevent_default(); let t = typed.get_untracked(); if t.trim().is_empty() { native::buzz(60); empty.set(true); let _ = document().query_selector(".talk .typed input").ok().flatten().map(|i| i.unchecked_into::<web_sys::HtmlElement>().focus()); } else { apply(a, &t); typed.set(String::new()); } }>
                <input type="text" class:bad=move || empty.get() && typed.with(|t| t.is_empty()) placeholder=move || if empty.get() { "Type what happened first" } else { "Or type it" } aria-label="Type what happened" prop:value=move || typed.get() on:input=move |e| typed.set(event_target_value(&e))/>
                <button type="submit">"Add"</button>
            </form>
        </div>
    }
}
