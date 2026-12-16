//! First-run setup, unlocking, and the emergency wipe control.
use crate::{app::*, backend::call, icon, native, pick::{self, PickField}};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use crate::talk::Dictate;
use taccare_core::api::Profile;
use taccare_core::spoken::Say;
use taccare_core::Identity;
use taccare_core::content::{ROLES, SERVICE_NAMES};
use wasm_bindgen::JsCast;

#[component]
pub fn PinPad(#[prop(into)] on_done: Callback<String>, #[prop(into)] note: Signal<String>) -> impl IntoView {
    let pin = RwSignal::new(String::new());
    let key = move |c: char| {
        native::buzz(10);
        pin.update(|p| p.push(c));
        if pin.with_untracked(|p| p.len() == 6) {
            let p = pin.get_untracked();
            pin.set(String::new());
            on_done.run(p);
        }
    };
    view! {
        <div class="pin">
            <p class="pin-note" role="status">{move || note.get()}</p>
            <div class="dots" aria-label=move || format!("{} of 6 digits", pin.with(|p| p.len()))>{(0..6).map(|i| view! { <span class:on=move || { pin.with(|p| p.len() > i) }></span> }).collect_view()}</div>
            <div class="keys">
                {['1', '2', '3', '4', '5', '6', '7', '8', '9'].map(|d| view! { <button on:click=move |_| key(d)>{d.to_string()}</button> })}
                <span></span><button on:click=move |_| key('0')>"0"</button><button class="fn" on:click=move |_| pin.update(|p| { p.pop(); })>"Delete"</button>
            </div>
        </div>
    }
}

/// What is still missing, in the order it is asked.
fn missing(p: &Profile) -> Option<&'static str> {
    if p.name.trim().is_empty() { Some("Enter your name.") } else if p.role.is_empty() { Some("Choose your role.") } else { None }
}

#[component]
pub fn ProfileFields(p: RwSignal<Profile>, #[prop(optional)] tried: RwSignal<bool>) -> impl IntoView {
    let a = app();
    let role = Signal::derive(move || p.with(|p| ROLES.iter().find(|r| r.0 == p.role).map_or(String::new(), |r| r.1.into())));
    let service = Signal::derive(move || p.with(|p| SERVICE_NAMES.iter().find(|r| r.0 == p.service).map_or(String::new(), |r| r.1.into())));
    let one = |v: Vec<String>| v.into_iter().next().unwrap_or_default();
    let no_name = move || tried.get() && p.with(|p| p.name.trim().is_empty());
    let scan = RwSignal::new(false);
    let read = RwSignal::new(String::new());
    let fill = Callback::new(move |i: Identity| {
        let mut got = vec![];
        p.update(|p| {
            if let Some(l) = &i.last {
                p.name = i.first.as_ref().map_or(l.clone(), |f| format!("{l}, {f}"));
                got.push("name");
            }
            if let Some(x) = i.last4.clone() {
                p.last4 = x;
                got.push("last 4");
            }
            if let Some(s) = i.service.clone().filter(|s| SERVICE_NAMES.iter().any(|n| n.0 == s)) {
                p.service = s;
                got.push("service");
            }
        });
        read.set(match got.len() {
            0 => "That was read, but your name is not on that side. Try the other side, or type it.".into(),
            _ => format!("Filled in your {}. Check it, then add the rest.", got.join(", ")),
        });
        scan.set(false);
    });
    view! {
        {move || if scan.get() {
            view! { <crate::lens::ScanMe done=fill close=Callback::new(move |()| scan.set(false))/> }.into_any()
        } else {
            view! { <button class="scan-me" on:click=move |_| { read.set(String::new()); scan.set(true) }>{icon("scan")}<span><b>"Scan my ID or dog tags"</b><small>"Fills in what it can"</small></span></button> }.into_any()
        }}
        {move || Some(read.get()).filter(|r| !r.is_empty()).map(|r| view! { <p class="read-note" role="status">{r}</p> })}
        <div class="name-row">
            <div class="voiced"><label class="field"><span>"Your name"</span><input type="text" autocomplete="off" autocapitalize="characters" enterkeyhint="done" placeholder="Last, First" class:bad=no_name aria-invalid=move || no_name().to_string() prop:value=move || p.with(|p| p.name.clone())
                on:keydown=move |e| if e.key() == "Enter" { let _ = e.target().unwrap().unchecked_into::<web_sys::HtmlElement>().blur(); }
                on:input=move |e| p.update(|p| p.name = event_target_value(&e))/></label><Dictate kind=Say::Name put=Callback::new(move |v| p.update(|p| p.name = v))/></div>
            <div class="voiced"><label class="field"><span>"Last 4"</span><input type="text" inputmode="numeric" maxlength="4" enterkeyhint="done" placeholder="0000" prop:value=move || p.with(|p| p.last4.clone()) on:input=move |e| p.update(|p| p.last4 = event_target_value(&e))/></label><Dictate kind=Say::Digits put=Callback::new(move |v: String| p.update(|p| p.last4 = v.chars().take(4).collect()))/></div>
        </div>
        <PickField label="Role" show=role bad=Signal::derive(move || tried.get() && p.with(|p| p.role.is_empty())) open=Callback::new(move |_| a.pick.set(Some(pick::roles(p.with_untracked(|p| p.role.clone()), Callback::new(move |v| p.update(|p| p.role = one(v)))))))/>
        <PickField label="Service" show=service open=Callback::new(move |_| a.pick.set(Some(pick::services(p.with_untracked(|p| p.service.clone()), Callback::new(move |v| p.update(|p| p.service = one(v)))))))/>
        <PickField label="Unit" show=Signal::derive(move || p.with(|p| p.unit.clone())) hint="Search or add" open=Callback::new(move |_| { let (u, s) = p.with_untracked(|p| (p.unit.clone(), p.service.clone())); a.pick.set(Some(pick::unit(a, u, &s, Callback::new(move |v| p.update(|p| p.unit = one(v)))))) })/>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    You,
    Pin,
    Duress,
    Making,
    Finger,
}

/// One question a page. The button at the foot never covers a field and always answers.
#[component]
pub fn Setup() -> impl IntoView {
    let a = app();
    let p = RwSignal::new(Profile { id: new_id(), ..Default::default() });
    let step = RwSignal::new(Step::You);
    let tried = RwSignal::new(false);
    let first = RwSignal::new(String::new());
    let pin = RwSignal::new(String::new());
    const ASK: &str = "Choose a 6-digit PIN";
    let note = RwSignal::new(ASK.to_string());
    let note2 = RwSignal::new("Choose a different PIN, or skip".to_string());
    let trying = RwSignal::new(false);
    let finish = move |duress: Option<String>| {
        step.set(Step::Making);
        spawn_local(async move {
            match call::<Value>("setup", json!({"pin": pin.get_untracked(), "duress": duress, "profile": p.get_untracked()})).await {
                Ok(_) => step.set(Step::Finger),
                Err(e) => {
                    a.error.set(Some(e));
                    step.set(Step::You);
                }
            }
        });
    };
    let enter = move || spawn_local(async move { a.enter().await });
    let finger = move || {
        trying.set(true);
        spawn_local(async move {
            if a.set_bio(true).await {
                a.enter().await;
            } else {
                trying.set(false);
            }
        });
    };
    let easy = |s: &str| { let b = s.as_bytes(); b.windows(2).all(|w| w[0] == w[1]) || b.windows(2).all(|w| w[1] == w[0] + 1) || b.windows(2).all(|w| w[0] == w[1] + 1) };
    let first_pin = Callback::new(move |v: String| {
        if easy(&v) {
            note.set("Too easy to guess. Choose another.".into());
        } else if first.with_untracked(|f| f.is_empty()) {
            first.set(v);
            note.set("Enter it again".into());
        } else if first.get_untracked() == v {
            pin.set(v);
            step.set(Step::Duress);
        } else {
            first.set(String::new());
            note.set("Those did not match. Choose a 6-digit PIN.".into());
        }
    });
    let duress = Callback::new(move |v: String| if v == pin.get_untracked() { note2.set("That is your unlock PIN. Choose a different one, or skip.".into()) } else { finish(Some(v)) });
    let back = move |_| {
        first.set(String::new());
        note.set(ASK.into());
        step.set(if step.get_untracked() == Step::Duress { Step::Pin } else { Step::You });
    };
    view! {
        <div class="gate setup">
            <header class="gate-top">
                {move || matches!(step.get(), Step::Pin | Step::Duress).then(|| view! { <button class="tool" aria-label="Back" on:click=back>{icon("back")}</button> })}
                <h1>{move || match step.get() { Step::You => "Set up TacCare", Step::Pin => "Your PIN", Step::Duress => "A second PIN", Step::Making => "Creating your keys", Step::Finger => "Face or fingerprint" }}</h1>
                <span class="count">{move || format!("{} of 4", match step.get() { Step::You => 1, Step::Pin => 2, Step::Duress | Step::Making => 3, Step::Finger => 4 })}</span>
            </header>
            <div class="gate-body">{move || match step.get() {
                Step::You => view! { <p class="lead">"This goes on every card you fill in."</p><ProfileFields p=p tried=tried/> }.into_any(),
                Step::Pin => view! { <p class="lead">"It always opens TacCare, even when gloves or blood stop the fingerprint reader."</p><PinPad on_done=first_pin note=note/> }.into_any(),
                Step::Duress => view! { <p class="lead">"Optional, for use under force. It erases everything and opens an empty app."</p><PinPad on_done=duress note=note2/> }.into_any(),
                Step::Making => view! { <p class="lead" role="status">"This takes a few seconds."</p> }.into_any(),
                Step::Finger => view! {
                    <div class="finger" class:on=move || trying.get()>{icon("finger")}</div>
                    <p class="lead">{move || bio_says(&a.bio_state())}</p>
                }.into_any(),
            }}</div>
            <footer class="gate-foot">
                {move || match step.get() {
                    Step::You => view! {
                        {move || tried.get().then(|| p.with(missing)).flatten().map(|m| view! { <p class="need" role="alert">{m}</p> })}
                        <button class="confirm" on:click=move |_| if p.with_untracked(missing).is_some() { native::buzz(60); tried.set(true) } else { step.set(Step::Pin) }>"Next"</button>
                    }.into_any(),
                    Step::Duress => view! { <button class="wide plain" on:click=move |_| finish(None)>"Skip"</button> }.into_any(),
                    Step::Finger => if a.bio_state() == "ready" {
                        view! { <button class="confirm" on:click=move |_| finger()>"Turn on"</button><button class="wide plain" on:click=move |_| enter()>"Use the PIN only"</button> }.into_any()
                    } else if can_add(&a.bio_state()) {
                        view! { <button class="confirm" on:click=move |_| a.send("bio_enroll", json!({}))>"Add one now"</button><button class="wide plain" on:click=move |_| enter()>"Use the PIN only"</button> }.into_any()
                    } else { view! { <button class="confirm" on:click=move |_| enter()>"Open TacCare"</button> }.into_any() },
                    _ => ().into_any(),
                }}
            </footer>
        </div>
    }
}

/// What face or fingerprint unlock needs, in words.
fn bio_says(state: &str) -> &'static str {
    match state {
        "ready" => "Open TacCare without typing the PIN.",
        "none" => "Add a fingerprint or face in the phone's settings, then come back here.",
        "weak" => "This phone's face unlock is not secure enough to protect patient records. Add a fingerprint instead.",
        "denied" => "Face ID is turned off for TacCare. Allow it in the phone's settings, then come back here.",
        "busy" => "The phone's sensor is busy. Try again in a moment.",
        _ => "This phone has no fingerprint or face reader that TacCare can use. Your PIN opens it.",
    }
}
pub fn can_add(state: &str) -> bool {
    matches!(state, "none" | "weak" | "denied")
}

/// The switch for face or fingerprint unlock. Always shown, and it says what is missing.
#[component]
pub fn BioSwitch() -> impl IntoView {
    let a = app();
    a.look_again();
    let on = move || a.prefs.with(|p| p.bio) && a.bio_state() == "ready";
    view! {
        <button class="bio-row" class:on=on aria-pressed=move || on().to_string() disabled=move || !matches!(a.bio_state().as_str(), "ready" | "none" | "weak" | "denied" | "busy") on:click=move |_| {
            let s = a.boot.with_untracked(|b| b.bio_state.clone());
            if s == "ready" { let on = !a.prefs.with_untracked(|p| p.bio); spawn_local(async move { a.set_bio(on).await; }); } else if can_add(&s) { a.send("bio_enroll", json!({})) } else { a.look_again() }
        }>
            {icon("finger")}
            <span><b>"Open with face or fingerprint"</b><small>{move || if on() { "On. Your PIN still works." } else { bio_says(&a.bio_state()) }}</small></span>
            {move || if can_add(&a.bio_state()) { view! { <em>"Add"</em> }.into_any() } else { view! { <i class="switch" class:on=on aria-hidden="true"></i> }.into_any() }}
        </button>
    }
}

#[component]
pub fn Lock() -> impl IntoView {
    let a = app();
    let note = RwSignal::new("Enter your PIN".to_string());
    let until = RwSignal::new(0i64);
    let bio = move || a.prefs.with(|p| p.bio && !p.capture_risk) && a.bio_state() == "ready";
    // Off, but this phone can do it. Asked for here, it is turned on as soon as the PIN is right.
    let offer = move || a.prefs.with(|p| !p.bio && !p.capture_risk) && a.bio_state() == "ready";
    let want = RwSignal::new(false);
    a.look_again();
    let try_bio = move || spawn_local(async move {
        match call::<bool>("unlock_bio", json!({})).await {
            Ok(true) => a.enter().await,
            Ok(false) => {}
            Err(e) => {
                // The face or finger changed, or the key was lost. Make a new one after the PIN.
                want.set(true);
                note.set(e);
            }
        }
    });
    if bio() && !a.boot.with_untracked(|b| b.state.is_empty()) {
        try_bio();
    }
    let go = Callback::new(move |pin: String| {
        note.set("Checking".into());
        spawn_local(async move {
            match call::<Value>("unlock", json!({"pin": pin})).await {
                Ok(v) if v == "Open" => {
                    if want.get_untracked() {
                        note.set("Now use your face or fingerprint".into());
                        a.set_bio(true).await;
                    }
                    a.enter().await
                }
                Ok(v) => {
                    native::buzz(120);
                    if let Some(ms) = v["Wait"]["ms"].as_i64() {
                        until.set(now_ms() + ms);
                        note.set("Too many tries. You can still record below.".into());
                    } else {
                        note.set(format!("Wrong PIN. {} tries left.", v["Wrong"]["left"].as_u64().unwrap_or(0)));
                    }
                }
                Err(e) => note.set(e),
            }
        });
    });
    let shown = Signal::derive(move || {
        let left = until.get() - a.now.get();
        if left > 0 { format!("Try again in {}:{:02}. You can still record below.", left / 60_000, left / 1000 % 60) } else { note.get() }
    });
    view! {
        <div class="gate lock">
            <h1>"TacCare"</h1>
            <PinPad on_done=go note=shown/>
            {move || bio().then(|| view! { <button class="wide plain" on:click=move |_| try_bio()>"Use face or fingerprint"</button> })}
            {move || offer().then(|| view! { <button class="wide plain" class:on=move || want.get() on:click=move |_| { want.set(true); note.set("Enter your PIN once. Then touch the sensor.".into()); native::buzz(15); }>{icon("finger")}"Set up face or fingerprint"</button> })}
            <button class="big fire-entry" on:click=move |_| a.fire.set(true)>{icon("fire")}"Record without unlocking"</button>
            <Wipe/>
        </div>
    }
}

/// Hold two seconds, then swipe. The only guarded action in the app.
#[component]
pub fn Wipe(#[prop(optional)] practice: bool) -> impl IntoView {
    let a = app();
    let since = RwSignal::new(0i64);
    let armed = RwSignal::new(false);
    let x = RwSignal::new(0.0f64);
    let drag = StoredValue::new(None::<f64>);
    let done = RwSignal::new(false);
    let short = RwSignal::new(false);
    let fire = move || {
        if practice {
            done.set(true);
            armed.set(false);
            native::buzz(200);
        } else {
            a.wipe();
        }
    };
    view! {
        <div class="wipe">
            {move || if done.get() {
                view! { <p role="status">"Practice done. In a real wipe everything would now be gone."</p><button class="plain" on:click=move |_| done.set(false)>"Practice again"</button> }.into_any()
            } else if armed.get() {
                view! {
                    <div class="slide" style:--x=move || format!("{}px", x.get())
                        on:pointerdown=move |e| { drag.set_value(Some(e.client_x() as f64)); let t: web_sys::Element = e.current_target().unwrap().unchecked_into(); let _ = t.set_pointer_capture(e.pointer_id()); }
                        on:pointermove=move |e| if let Some(s) = drag.get_value() { x.set((e.client_x() as f64 - s).max(0.0)); }
                        on:pointerup=move |e| { let t: web_sys::Element = e.current_target().unwrap().unchecked_into(); let w = t.get_bounding_client_rect().width(); drag.set_value(None); if x.get_untracked() > w * 0.55 { fire() } x.set(0.0); }>
                        <span class="knob"></span><b>"Swipe right to erase"</b>
                    </div>
                    <button class="plain" on:click=move |_| armed.set(false)>"Cancel"</button>
                }.into_any()
            } else {
                view! {
                    <button class="hold" class:going=move || since.get() != 0
                        on:contextmenu=move |e| e.prevent_default()
                        on:pointerdown=move |_| { let t = now_ms(); since.set(t); spawn_local(async move { sleep(2000).await; if since.try_get_untracked() == Some(t) { native::buzz(100); armed.set(true); since.set(0); } }) }
                        on:pointerup=move |_| { short.set(true); since.set(0) } on:pointerleave=move |_| since.set(0) on:pointercancel=move |_| since.set(0)>
                        <span>{move || match (short.get(), practice) { (true, _) => "Keep holding for 2 seconds", (_, true) => "Practice: hold to erase", _ => "Emergency: hold to erase" }}</span>
                    </button>
                }.into_any()
            }}
        </div>
    }
}
