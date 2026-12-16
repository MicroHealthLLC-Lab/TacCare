mod advise;
mod app;
mod backend;
mod body_view;
mod chat;
mod card_view;
mod figure;
mod find;
mod gate;
mod lens;
mod native;
mod people;
mod pick;
mod settings;
mod sheets;
mod talk;

use app::*;
use leptos::prelude::*;
use taccare_core::timers::{self, Level};
use taccare_core::*;
use wasm_bindgen::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(Root);
}

pub fn icon(name: &'static str) -> impl IntoView {
    let d = match name {
        "menu" => "M4 7h16M4 12h16M4 17h16",
        "mic" => "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zM5 11a7 7 0 0 0 14 0M12 18v3",
        "camera" => "M4 8h3l2-3h6l2 3h3v11H4zM12 10a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z",
        "plus" => "M12 5v14M5 12h14",
        "close" => "M6 6l12 12M18 6L6 18",
        "fire" => "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
        "next" => "M5 4.500h10M5 4.500v15M15 4.500l-2.500 3.500 2.500 3.500H5",
        "scan" => "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M7 12h10",
        "flip" => "M4 8h13l-3-3M20 16H7l3 3",
        "lock" => "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
        "back" => "M14 5l-7 7 7 7",
        "down" => "M6 9l6 6 6-6",
        "check" => "M5 12.5l4.5 4.5L19 7.5",
        "search" => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4.5 4.5",
        "send" => "M4 12h13M12 6l6 6-6 6",
        "receive" => "M12 4v11M6.5 10.5L12 16l5.5-5.5M5 20h14",
        "clock" => "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM12 8v4.5l3 2",
        "people" => "M9 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM3.5 19c0-3 2.5-5 5.5-5s5.5 2 5.5 5M16 11a2.5 2.5 0 1 0-1-4.8M16.5 14c2.4.2 4 1.900 4 4.500",
        "settings" => "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4z",
        "done" => "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zM8.500 12.200l2.500 2.500 4.500-5",
        "walk" => "M5 6h.01M5 12h.01M5 18h.01M9 6h10M9 12h10M9 18h6",
        "loud" => "M4 9.5v5h3.5L12 18.500V5.500L7.500 9.500zM15.500 9a4 4 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11",
        "mute" => "M4 9.500v5h3.500L12 18.500V5.500L7.500 9.500zM16 10l4 4M20 10l-4 4",
        "finger" => "M6 11a6 6 0 0 1 12 0v2M9 20c-1.500-2-2-4.500-2-7M12 11v3c0 2.500.6 4.500 1.800 6M9.500 12a2.500 2.500 0 0 1 5 0v2.500c0 1.600.4 3 1.200 4.200",
        _ => "",
    };
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d=d/></svg> }
}

/// A box on the form: tap to mark it.
pub fn mark(label: impl Into<String>, class: impl Fn() -> &'static str + Send + Sync + 'static, go: impl Fn() + Send + Sync + 'static) -> impl IntoView {
    let label = label.into();
    let class = StoredValue::new(class);
    view! {
        <button class=move || format!("mark-btn {}", class.with_value(|c| c())) aria-pressed=move || (!class.with_value(|c| c()).is_empty()).to_string() on:click=move |_| go()>
            <span class="box" aria-hidden="true"></span><span>{label}</span>
        </button>
    }
}

#[component]
fn Root() -> impl IntoView {
    let a = App::new();
    provide_context(a);
    leptos::task::spawn_local(a.start());
    // One clock for every timer on screen.
    let tick = Closure::<dyn Fn()>::new(move || {
        let now = now_ms();
        a.now.set(now);
        if a.toast.with_untracked(|t| t.as_ref().is_some_and(|t| t.until < now)) {
            a.toast.set(None);
        }
        let idle = a.prefs.with_untracked(|p| p.relock_min) as i64 * 60_000;
        if a.gate.get_untracked() == Gate::Open && idle > 0 && now - a.last_touch.get_value() > idle && a.mic.get_untracked() == Mic::Off {
            a.lock();
        }
        // Android does not always say that the person is back from the phone's settings.
        if now / 1000 % 3 == 0 && a.boot.with_untracked(|b| gate::can_add(&b.bio_state)) {
            a.look_again();
        }
        if a.gate.get_untracked() == Gate::Open && now / 1000 % 30 == 0 && !a.prefs.with_untracked(|p| p.radio_silent) {
            a.sync_now(true);
        }
    });
    // Back from the phone's settings, perhaps with a new fingerprint.
    let back = Closure::<dyn Fn()>::new(move || a.look_again());
    let _ = window().add_event_listener_with_callback("focus", back.as_ref().unchecked_ref());
    let _ = document().add_event_listener_with_callback("visibilitychange", back.as_ref().unchecked_ref());
    back.forget();
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), 1000);
    tick.forget();
    Effect::new(move |_| {
        let on = a.cur.get().is_some();
        leptos::task::spawn_local(native::keep_awake(on));
    });
    lens::listen_findings(a);
    advise::reader(a);
    view! {
        <div class="root" class:lefty=move || a.prefs.with(|p| p.lefty) on:pointerdown=move |_| a.last_touch.set_value(now_ms()) on:keydown=move |_| a.last_touch.set_value(now_ms())>
            {move || match (a.gate.get(), a.fire.get()) {
                (Gate::Loading, _) => view! { <div class="blank"></div> }.into_any(),
                (Gate::Setup, _) => view! { <gate::Setup/> }.into_any(),
                (Gate::Open, true) | (Gate::Locked, true) => view! { <body_view::Fire/> }.into_any(),
                (Gate::Locked, false) => view! { <gate::Lock/> }.into_any(),
                (Gate::Open, false) => view! { <Shell/> }.into_any(),
            }}
            {move || a.sheet.get().map(|s| view! { <sheets::SheetHost sheet=s/> })}
            {move || a.pick.get().map(|p| view! { <pick::PickHost pick=p/> })}
            {move || a.error.get().map(|e| view! {
                <div class="alert" role="alert"><span>{e}</span><button on:click=move |_| a.error.set(None)>"Close"</button></div>
            })}
        </div>
    }
}

#[component]
fn Shell() -> impl IntoView {
    let a = app();
    view! {
        <header class="top">
            <p class="cui">"CUI when filled in"</p>
            <Strip/>
            <Band/>
            <advise::NextLine/>
        </header>
        <div class="stage">
            <aside class="pane-list"><People/></aside>
            <main class="pane-main">
                {move || if a.cur.get().is_none() {
                    view! { <Empty/> }.into_any()
                } else {
                    match a.mode.get() {
                        Mode::Card => view! { <card_view::CardView/> }.into_any(),
                        Mode::Body => view! { <body_view::BodyView/> }.into_any(),
                        Mode::Talk => view! { <talk::TalkView/> }.into_any(),
                        Mode::Chat => view! { <chat::ChatView/> }.into_any(),
                    }
                }}
            </main>
            <aside class="pane-side"><h2>"Timeline"</h2><sheets::Timeline/></aside>
        </div>
        <footer class="bottom">
            <ToastBar/>
            <nav class="bar">
                <div class="modes" role="group" aria-label="Way of recording">
                    {[(Mode::Card, "Card", "card"), (Mode::Body, "Body", "body"), (Mode::Talk, "Talk", "talk"), (Mode::Chat, "Chat", "chat")].map(|(m, t, k)| view! {
                        <button class:on=move || a.mode.get() == m aria-pressed=move || (a.mode.get() == m).to_string()
                            on:click=move |_| { a.mode.set(m); a.set_prefs(|p| p.mode = k.into()); }>{t}</button>
                    })}
                </div>
                <button class="round" aria-label="Camera" on:click=move |_| a.sheet.set(Some(Sheet::Camera))>{icon("camera")}</button>
                <talk::MicButton/>
            </nav>
        </footer>
    }
}

#[component]
fn Empty() -> impl IntoView {
    let a = app();
    view! {
        <div class="empty">
            <div class="hello"><b>{move || a.profile.with(|p| p.name.clone())}</b><span>{move || a.profile.with(|p| { let r = taccare_core::content::ROLES.iter().find(|r| r.0 == p.role).map_or("", |r| r.1); [r, p.unit.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ") })}</span></div>
            <button class="blank-card" on:click=move |_| a.next_casualty()>
                <i class="punch" aria-hidden="true"></i><span class="rules" aria-hidden="true"></span>
                <span class="go">{icon("plus")}"Start a casualty"</span>
            </button>
            {move || (!a.prefs.with(|p| p.bio) && a.bio_state() != "no" && !a.bio_state().is_empty()).then(|| view! { <gate::BioSwitch/> })}
            <div class="list">
                {move || (!a.recs.with(Vec::is_empty)).then(|| view! { <button on:click=move |_| a.sheet.set(Some(Sheet::Find(String::new())))>{icon("search")}<span>"Find a record"<small>"Everyone on this phone, open or closed"</small></span></button> })}
                <button on:click=move |_| a.sheet.set(Some(Sheet::Scan))>{icon("scan")}<span>"Scan an ID card or dog tag"<small>"Starts a casualty, or finds the one already here"</small></span></button>
                <button on:click=move |_| a.sheet.set(Some(Sheet::Receive))>{icon("receive")}<span>"Receive a casualty"<small>"From another phone"</small></span></button>
                <button on:click=move |_| a.sheet.set(Some(Sheet::Roster))>{icon("people")}<span>"Unit roster"<small>{move || { let n: usize = a.rosters.with(|r| r.iter().map(|r| r.people.len()).sum()); if n == 0 { "None loaded. With one, a name is one tap.".to_string() } else { format!("{n} people loaded") } }}</small></span></button>
                {move || a.models.with(|m| m.vision_supported && !m.vision).then(|| view! { <button on:click=move |_| { a.tab.set("ai"); a.sheet.set(Some(Sheet::Settings)) }>{icon("plus")}<span>"Add the AI"<small>"Reads ID cards, notes and photos, all on this phone. A 2.5 GB download."</small></span></button> })}
            </div>
        </div>
    }
}

pub fn tint(n: u32) -> String {
    format!("tint{}", (n.max(1) - 1) % 6)
}

#[component]
fn Strip() -> impl IntoView {
    let a = app();
    view! {
        <div class="strip">
            <div class="chips">
                {move || {
                    let cur = a.cur.get();
                    a.recs.with(|r| r.iter().rev().map(|r| (r.id.clone(), r.number, Card::build(&r.events).closed)).collect::<Vec<_>>()).into_iter().filter(|(id, _, closed)| !closed || Some(id) == cur.as_ref()).map(|(id, n, _)| {
                        let on = Some(&id) == cur.as_ref();
                        view! { <button class=format!("chip {}", tint(n)) class:on=on aria-pressed=on.to_string() on:click=move |_| { a.cur.set(Some(id.clone())); a.toast.set(None); }>{format!("C{n}")}</button> }
                    }).collect_view()
                }}
            </div>
            {move || (a.recs.with(Vec::len) > 1).then(|| view! { <button class="tool" aria-label="Find a record" on:click=move |_| a.sheet.set(Some(Sheet::Find(String::new())))>{icon("search")}</button> })}
            <button class="tool" aria-label="New casualty" on:click=move |_| a.next_casualty()>{icon("plus")}</button>
            <button class="tool" aria-label="Under fire screen" on:click=move |_| { a.sheet.set(None); a.fire.set(true); }>{icon("fire")}</button>
            <button class="tool" aria-label="Menu" on:click=move |_| a.sheet.set(Some(Sheet::Menu))>{icon("menu")}</button>
        </div>
    }
}

/// Who this is and what is running. Never scrolls away.
#[component]
fn Band() -> impl IntoView {
    let a = app();
    let slow = Memo::new(move |_| a.now.get() / 5000 * 5000);
    move || {
        a.cur.get().map(|_| {
            let c = a.card.get();
            let chips = timers::chips(&c, slow.get());
            let name = c.identity.display();
            let unnamed = name.is_none();
            view! {
                <div class=format!("band {}", tint(c.number))>
                    <button class="who" on:click=move |_| a.sheet.set(Some(Sheet::Identity))>
                        <b>{c.label()}</b>
                        <span class:dim=unnamed>{name.unwrap_or_else(|| "Add identity".into())}</span>
                    </button>
                    {c.evac.map(|e| view! { <span class="evac">{e.label()}</span> })}
                    <div class="timers">
                        {(c.unconfirmed > 0).then(|| view! { <button class="timer unsure" on:click=move |_| a.mode.set(Mode::Talk)>{format!("{} to confirm", c.unconfirmed)}</button> })}
                        {chips.into_iter().map(|t| {
                            let lv = match t.level { Level::Info => "", Level::Due => " due", Level::Late => " late" };
                            let detail = t.detail;
                            view! { <button class=format!("timer {}{lv}", t.key) title=detail on:click=move |_| a.toast.set(Some(Toast { text: detail.into(), ids: vec![], until: now_ms() + 8000, ask_avpu: false }))>{t.text}</button> }
                        }).collect_view()}
                    </div>
                </div>
            }
        })
    }
}

#[component]
fn ToastBar() -> impl IntoView {
    let a = app();
    move || {
        a.toast.get().map(|t| {
            let ids = t.ids.clone();
            let can = !ids.is_empty();
            view! {
                <div class="toast" role="status">
                    <div class="toast-row">
                        <span>{t.text}</span>
                        {can.then(|| view! { <button class="undo" on:click=move |_| a.void(ids.clone())>"Undo"</button> })}
                    </div>
                    {can.then(|| view! { <div class="toast-row small">
                        {if t.ask_avpu {
                            view! { <span>"AVPU?"</span> {Avpu::ALL.map(|v| view! { <button aria-label=v.word() on:click=move |_| a.record(Body::Vitals { v: Vitals { avpu: Some(v), ..Default::default() } })>{v.letter()}</button> })} }.into_any()
                        } else {
                            view! { <span>"Earlier:"</span> {[1, 5, 10].map(|m| view! { <button on:click=move |_| a.earlier(m)>{format!("-{m} min")}</button> })} }.into_any()
                        }}
                    </div> })}
                </div>
            }
        })
    }
}

/// Casualty list for wide screens.
#[component]
fn People() -> impl IntoView {
    let a = app();
    view! {
        <h2>"Casualties"</h2>
        {move || {
            let cur = a.cur.get();
            a.recs.with(|r| r.iter().rev().map(|r| { let mut c = Card::build(&r.events); c.number = r.number; (r.id.clone(), c) }).collect::<Vec<_>>()).into_iter().map(|(id, c)| {
                let on = Some(&id) == cur.as_ref();
                view! {
                    <button class=format!("row {}", tint(c.number)) class:on=on on:click=move |_| a.cur.set(Some(id.clone()))>
                        <b>{c.label()}</b>
                        <span>{c.identity.display().unwrap_or_else(|| "Unidentified".into())}<small>{if c.closed { "Closed".to_string() } else { c.evac.map(|e| e.label().to_string()).unwrap_or_default() }}</small></span>
                    </button>
                }
            }).collect_view()
        }}
    }
}
