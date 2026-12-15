//! First-run setup, unlocking, and the emergency wipe control.
use crate::{app::*, backend::call, icon, mark, native};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use taccare_core::api::Profile;
use taccare_core::content::{ROLES, SERVICES};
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

#[component]
pub fn ProfileFields(p: RwSignal<Profile>) -> impl IntoView {
    view! {
        <label class="field"><span>"Your name (Last, First)"</span><input type="text" autocomplete="off" prop:value=move || p.with(|p| p.name.clone()) on:input=move |e| p.update(|p| p.name = event_target_value(&e))/></label>
        <label class="field"><span>"Last 4"</span><input type="text" inputmode="numeric" maxlength="4" prop:value=move || p.with(|p| p.last4.clone()) on:input=move |e| p.update(|p| p.last4 = event_target_value(&e))/></label>
        <label class="field"><span>"Unit"</span><input type="text" autocomplete="off" prop:value=move || p.with(|p| p.unit.clone()) on:input=move |e| p.update(|p| p.unit = event_target_value(&e))/></label>
        <h3>"Role"</h3>
        <div class="grid2">{ROLES.iter().map(|(k, t)| mark(*t, move || if p.with(|p| p.role == *k) { "on" } else { "" }, move || p.update(|p| p.role = (*k).into()))).collect_view()}</div>
        <h3>"Service"</h3>
        <div class="grid3">{SERVICES.iter().map(|s| mark(*s, move || if p.with(|p| p.service == *s) { "on" } else { "" }, move || p.update(|p| p.service = (*s).into()))).collect_view()}</div>
    }
}

#[component]
pub fn Setup() -> impl IntoView {
    let a = app();
    let p = RwSignal::new(Profile { id: new_id(), ..Default::default() });
    let step = RwSignal::new(0);
    let first = RwSignal::new(String::new());
    let pin = RwSignal::new(String::new());
    let note = RwSignal::new("Choose a 6-digit PIN".to_string());
    let finish = move |duress: Option<String>| {
        step.set(3);
        spawn_local(async move {
            match call::<Value>("setup", json!({"pin": pin.get_untracked(), "duress": duress, "profile": p.get_untracked()})).await {
                Ok(_) => a.enter().await,
                Err(e) => {
                    a.error.set(Some(e));
                    step.set(0);
                }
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
            step.set(2);
        } else {
            first.set(String::new());
            note.set("Those did not match. Choose a 6-digit PIN.".into());
        }
    });
    let duress = Callback::new(move |v: String| if v != pin.get_untracked() { finish(Some(v)) });
    view! {
        <div class="gate">
            <h1>"TacCare"</h1>
            {move || match step.get() {
                0 => view! {
                    <p class="lead">"Set up once, before the mission. Your name goes on each card you fill in."</p>
                    <ProfileFields p=p/>
                    <button class="confirm stick" disabled=move || p.with(|p| p.name.trim().is_empty() || p.role.is_empty()) on:click=move |_| step.set(1)>"Next: PIN"</button>
                }.into_any(),
                1 => view! { <p class="lead">"The PIN opens TacCare when gloves, masks or blood stop the fingerprint or face reader."</p><PinPad on_done=first_pin note=note/> }.into_any(),
                2 => view! {
                    <p class="lead">"Optional: a second PIN for use under force. It erases everything and opens an empty app. Records that have not synced are lost for good."</p>
                    <PinPad on_done=duress note=Signal::stored("Choose a different PIN, or skip".to_string())/>
                    <button class="wide plain" on:click=move |_| finish(None)>"Skip"</button>
                }.into_any(),
                _ => view! { <p class="lead" role="status">"Creating your keys"</p> }.into_any(),
            }}
        </div>
    }
}

#[component]
pub fn Lock() -> impl IntoView {
    let a = app();
    let note = RwSignal::new("Enter your PIN".to_string());
    let until = RwSignal::new(0i64);
    let bio = move || a.prefs.with(|p| p.bio && !p.capture_risk) && a.boot.with(|b| b.bio_available);
    let try_bio = move || spawn_local(async move {
        match call::<bool>("unlock_bio", json!({})).await {
            Ok(true) => a.enter().await,
            Ok(false) => {}
            Err(e) => note.set(e),
        }
    });
    if bio() && !a.boot.with_untracked(|b| b.state.is_empty()) {
        try_bio();
    }
    let go = Callback::new(move |pin: String| {
        note.set("Checking".into());
        spawn_local(async move {
            match call::<Value>("unlock", json!({"pin": pin})).await {
                Ok(v) if v == "Open" => a.enter().await,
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
                        on:pointerup=move |_| since.set(0) on:pointerleave=move |_| since.set(0) on:pointercancel=move |_| since.set(0)>
                        <span>{if practice { "Practice: hold to erase" } else { "Emergency: hold to erase" }}</span>
                    </button>
                }.into_any()
            }}
        </div>
    }
}
