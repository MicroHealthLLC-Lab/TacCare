use crate::{app::*, backend::call, gate::{PinPad, ProfileFields, Wipe}, mark};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use taccare_core::api::*;
use taccare_core::content;

fn mb(b: u64) -> String {
    if b < 1_000_000 { format!("{} KB", b / 1000) } else if b < 1_000_000_000 { format!("{:.1} MB", b as f64 / 1e6) } else { format!("{:.2} GB", b as f64 / 1e9) }
}

#[component]
pub fn Settings() -> impl IntoView {
    let a = app();
    let tab = a.tab;
    view! {
        <div class="seg wrap tabs">{[("sync", "Sync"), ("storage", "Storage"), ("display", "Display"), ("security", "Security"), ("ai", "AI"), ("you", "You"), ("about", "About")].map(|(k, t)| view! { <button class:on=move || tab.get() == k on:click=move |_| tab.set(k)>{t}</button> })}</div>
        {move || match tab.get() {
            "sync" => view! { <Sync/> }.into_any(),
            "storage" => view! { <Storage/> }.into_any(),
            "display" => view! { <Display/> }.into_any(),
            "security" => view! { <Security/> }.into_any(),
            "ai" => view! { <Ai/> }.into_any(),
            "you" => {
                let p = RwSignal::new(a.profile.get_untracked());
                view! { <ProfileFields p=p/><button class="confirm stick" on:click=move |_| { let v = p.get_untracked(); a.profile.set(v.clone()); a.send("secret_put", json!({"k": "profile", "v": v})); a.sheet.set(None) }>"Save"</button> }.into_any()
            }
            _ => view! { <About/> }.into_any(),
        }}
    }
}

fn toggle(a: App, t: &'static str, get: fn(&Prefs) -> bool, put: fn(&mut Prefs, bool)) -> impl IntoView {
    mark(t, move || if a.prefs.with(get) { "on" } else { "" }, move || { let v = !a.prefs.with_untracked(get); a.set_prefs(|p| put(p, v)) })
}

/// Certificate files come as text (PEM) or as bytes (DER). Both end up as text.
fn pem(b: &[u8]) -> Option<String> {
    use base64::Engine;
    if let Ok(t) = std::str::from_utf8(b) {
        return t.contains("-----BEGIN CERTIFICATE-----").then(|| t.to_string());
    }
    b.starts_with(&[0x30, 0x82]).then(|| format!("-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n", base64::engine::general_purpose::STANDARD.encode(b).as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join("\n")))
}

#[component]
fn Sync() -> impl IntoView {
    let a = app();
    let s = RwSignal::new(Server { auth: "none".into(), adapter: "fhir".into(), download: true, ..Default::default() });
    let usage = RwSignal::new(Value::Null);
    let test = RwSignal::new(String::new());
    let load = move || spawn_local(async move {
        if let Ok(v) = call::<Value>("usage", json!({})).await { let _ = usage.try_set(v); }
    });
    spawn_local(async move {
        if let Ok(Some(v)) = call::<Option<Server>>("secret_get", json!({"k": "server"})).await { let _ = s.try_set(v); }
    });
    load();
    Effect::new(move |_| { if !a.syncing.get() { load() } });
    let save = move || a.send("secret_put", json!({"k": "server", "v": s.get_untracked()}));
    let text = move |label: &'static str, secret: bool, get: fn(&Server) -> String, put: fn(&mut Server, String)| view! {
        <label class="field"><span>{label}</span><input type=if secret { "password" } else { "text" } autocomplete="off" autocapitalize="off" spellcheck="false" prop:value=move || s.with(get) on:change=move |e| { s.update(|s| put(s, event_target_value(&e).trim().into())); save() }/></label>
    };
    view! {
        {toggle(a, "Radio silence: send nothing", |p| p.radio_silent, |p, v| p.radio_silent = v)}
        <div class="tally">
            <span><b>{move || usage.with(|u| u["unsynced_entries"].as_u64().unwrap_or(0))}</b>" entries waiting"</span>
            <span><b>{move || usage.with(|u| u["unsynced_photos"].as_u64().unwrap_or(0))}</b>" photos waiting"</span>
        </div>
        <button class="confirm" disabled=move || a.syncing.get() || a.prefs.with(|p| p.radio_silent) on:click=move |_| a.sync_now(false)>{move || if a.syncing.get() { "Syncing" } else { "Sync now" }}</button>
        {move || { let r = a.sync.get(); (!r.message.is_empty()).then(|| view! { <p class="hint" role="status">{r.message.clone()}</p>{r.kept_back.iter().map(|k| view! { <p class="hint">{k.clone()}</p> }).collect_view()} }) }}
        <h3>"Server"</h3>
        {text("FHIR address", false, |s| s.url.clone(), |s, v| s.url = v)}
        <div class="grid3">{[("none", "No sign-in"), ("token", "Token"), ("client", "Client ID")].map(|(k, t)| mark(t, move || if s.with(|s| s.auth == k) { "on" } else { "" }, move || { s.update(|s| s.auth = k.into()); save() }))}</div>
        {move || match s.with(|s| s.auth.clone()).as_str() {
            "token" => text("Access token", true, |s| s.token.clone(), |s, v| s.token = v).into_any(),
            "client" => view! { {text("Token address (blank: ask the server)", false, |s| s.token_url.clone(), |s, v| s.token_url = v)}{text("Client ID", false, |s| s.client_id.clone(), |s, v| s.client_id = v)}{text("Client secret", true, |s| s.client_secret.clone(), |s, v| s.client_secret = v)} }.into_any(),
            _ => ().into_any(),
        }}
        <h3>"Certificate authority"</h3>
        <p class="hint">{move || if s.with(|s| s.ca.is_empty()) { "Only for a network with its own authority, such as a military one. Then only that authority is trusted for this server." } else { "Your own authority is loaded. Only servers it vouches for are trusted." }}</p>
        {move || if s.with(|s| s.ca.is_empty()) {
            view! { <label class="file">"Choose the certificate file"<small>".pem, .crt or .cer"</small><input type="file" accept=".pem,.crt,.cer,.der" on:change=move |e| {
                let i: web_sys::HtmlInputElement = event_target(&e);
                let Some(f) = i.files().and_then(|f| f.get(0)) else { return };
                spawn_local(async move {
                    let Ok(b) = wasm_bindgen_futures::JsFuture::from(f.array_buffer()).await else { return };
                    match pem(&js_sys::Uint8Array::new(&b).to_vec()) { Some(p) => { s.update(|s| s.ca = p); save(); test.set("Certificate loaded. Test the connection.".into()) } None => test.set("That file is not a certificate.".into()) }
                });
            }/></label> }.into_any()
        } else { view! { <button class="wide plain" on:click=move |_| { s.update(|s| s.ca.clear()); save() }>"Remove my certificate authority"</button> }.into_any() }}
        <h3>"Record system"</h3>
        <div class="grid2">{[("fhir", "Any FHIR R4 system"), ("simplr", "SimplR EHR")].map(|(k, t)| mark(t, move || if s.with(|s| s.adapter == k) { "on" } else { "" }, move || { s.update(|s| s.adapter = k.into()); save() }))}</div>
        {move || (s.with(|s| s.adapter == "simplr")).then(|| view! { <p class="hint">"SimplR EHR cannot link TacCare entries to a patient yet, so nothing is sent to it. Entries stay on this phone."</p> })}
        {mark("Also download my casualties", move || if s.with(|s| s.download) { "on" } else { "" }, move || { s.update(|s| s.download = !s.download); save() })}
        {toggle(a, "Wi-Fi only", |p| p.wifi_only, |p, v| p.wifi_only = v)}
        <button class="wide plain" on:click=move |_| { test.set("Asking the server".into()); spawn_local(async move { test.set(match call::<SyncReport>("sync_test", json!({})).await { Ok(r) => r.message, Err(e) => e }) }) }>"Test connection"</button>
        <p class="hint" role="status">{move || test.get()}</p>
    }
}

#[component]
fn Storage() -> impl IntoView {
    let a = app();
    let usage = RwSignal::new(Value::Null);
    let note = RwSignal::new(String::new());
    let gone = RwSignal::new(Vec::<Value>::new());
    let busy = RwSignal::new(false);
    let load = move || spawn_local(async move {
        if let Ok(v) = call::<Value>("usage", json!({})).await { let _ = usage.try_set(v); }
        if let Ok(v) = call::<Vec<Value>>("stubs", json!({})).await { let _ = gone.try_set(v); }
    });
    load();
    let n = move |k: &str| usage.with(|u| u[k].as_u64().unwrap_or(0));
    view! {
        <div class="tally"><span><b>{move || mb(n("total"))}</b>" used"</span><span><b>{move || mb(n("photos"))}</b>" photos"</span><span><b>{move || n("offloaded")}</b>" on server only"</span></div>
        <h3>"Limit for casualty data"</h3>
        <div class="grid3">{[(512, "0.5 GB"), (1024, "1 GB"), (2048, "2 GB"), (4096, "4 GB"), (8192, "8 GB")].map(|(v, t)| mark(t, move || if a.prefs.with(|p| p.limit_mb == v) { "on" } else { "" }, move || a.set_prefs(|p| p.limit_mb = v)))}</div>
        <p class="hint">"At the limit, TacCare removes closed cards the server has confirmed, oldest first. Anything that has not synced is never removed."</p>
        <h3>"Also remove synced cards after"</h3>
        <div class="grid3">{[(0, "Never"), (7, "7 days"), (30, "30 days")].map(|(v, t)| mark(t, move || if a.prefs.with(|p| p.remove_after_days == v) { "on" } else { "" }, move || a.set_prefs(|p| p.remove_after_days = v)))}</div>
        <button class="wide" on:click=move |_| spawn_local(async move { note.set(match call::<u64>("offload_now", json!({})).await { Ok(0) => "Nothing can be removed yet. Cards must be closed and synced first.".into(), Ok(b) => format!("Removed {}.", mb(b)), Err(e) => e }); load(); a.reload().await })>"Remove synced cards now"</button>
        <p class="hint" role="status">{move || note.get()}</p>
        {move || gone.with(|g| !g.is_empty()).then(|| view! { <h3>"On the server only"</h3> })}
        <div class="list">{move || gone.get().into_iter().map(|g| {
            let (id, n, day) = (g["id"].as_str().unwrap_or("").to_string(), g["number"].as_u64().unwrap_or(0), taccare_core::timers::form_date(g["created"].as_i64().unwrap_or(0), a.offset()));
            view! { <button disabled=move || busy.get() on:click=move |_| { let id = id.clone(); busy.set(true); note.set(format!("Bringing C{n} back")); spawn_local(async move {
                let r = call::<usize>("restore", json!({"id": id})).await;
                let _ = note.try_set(match r { Ok(0) => format!("C{n} is back on this phone."), Ok(m) => format!("C{n} is back, but {m} of its photos are not on the server."), Err(e) => e });
                let _ = busy.try_set(false); load(); a.reload().await;
            }) }>{format!("Bring back C{n}")}<small>{format!("From {day}")}</small></button> }
        }).collect_view()}</div>
    }
}

#[component]
fn Display() -> impl IntoView {
    let a = app();
    view! {
        <h3>"Appearance"</h3>
        <div class="grid2">{[("auto", "Match phone"), ("day", "Light"), ("night", "Dark"), ("blackout", "Blackout")].map(|(k, t)| mark(t, move || if a.prefs.with(|p| p.theme == k) { "on" } else { "" }, move || a.set_prefs(|p| p.theme = k.into())))}</div>
        <p class="hint">"Blackout is dim red on black. It has not been tested with night-vision devices."</p>
        <h3>"Time"</h3>
        <div class="grid2">{mark("Local (L)", move || if a.prefs.with(|p| !p.zulu) { "on" } else { "" }, move || a.set_prefs(|p| p.zulu = false))}{mark("Zulu (Z)", move || if a.prefs.with(|p| p.zulu) { "on" } else { "" }, move || a.set_prefs(|p| p.zulu = true))}</div>
        <h3>"Hands"</h3>
        {toggle(a, "Left-handed layout", |p| p.lefty, |p, v| p.lefty = v)}
        {toggle(a, "Under fire: I work from the head", |p| p.from_head, |p, v| p.from_head = v)}
        <h3>"My tourniquet"</h3>
        <div class="grid3">{content::TQ_TYPES.iter().map(|t| mark(*t, move || if a.prefs.with(|p| p.tq_type == *t) { "on" } else { "" }, move || a.set_prefs(|p| p.tq_type = (*t).into()))).collect_view()}</div>
    }
}

#[component]
fn Security() -> impl IntoView {
    let a = app();
    let changing = RwSignal::new(false);
    let note = RwSignal::new("Enter a new 6-digit PIN".to_string());
    let first = StoredValue::new(String::new());
    let step = Callback::new(move |v: String| {
        let f = first.get_value();
        if f.is_empty() { first.set_value(v); note.set("Enter it again".into()); } else if f == v {
            a.send("change_pin", json!({"pin": v}));
            first.set_value(String::new()); changing.set(false); note.set("Enter a new 6-digit PIN".into());
        } else { first.set_value(String::new()); note.set("Those did not match. Enter a new PIN.".into()); }
    });
    view! {
        <crate::gate::BioSwitch/>
        {toggle(a, "Capture risk: PIN only until I turn this off", |p| p.capture_risk, |p, v| p.capture_risk = v)}
        {toggle(a, "Block screenshots", |p| p.block_screenshots, |p, v| p.block_screenshots = v)}
        <h3>"Lock after"</h3>
        <div class="grid4">{[(5, "5 min"), (15, "15 min"), (60, "1 hour"), (0, "Never")].map(|(v, t)| mark(t, move || if a.prefs.with(|p| p.relock_min == v) { "on" } else { "" }, move || a.set_prefs(|p| p.relock_min = v)))}</div>
        <button class="wide" on:click=move |_| changing.update(|c| *c = !*c)>"Change PIN"</button>
        {move || changing.get().then(|| view! { <p class="hint">"This also removes the second PIN for use under force."</p><PinPad on_done=step note=note/> })}
        <h3>"Emergency wipe"</h3>
        <p class="hint">"Erases every record, photo, roster and sign-in on this phone at once. Records that have not synced are lost for good. It also works from the lock screen."</p>
        <Wipe practice=true/>
        <Wipe/>
    }
}

/// Everything about the AI in one place: what it is for, whether it is here, and on or off.
#[component]
fn Ai() -> impl IntoView {
    let a = app();
    let busy = RwSignal::new(false);
    spawn_local(a.look_models());
    spawn_local(async move {
        // Keeps the download percentage current until this screen is closed.
        while let Some(b) = busy.try_get_untracked() {
            if b || a.models.with_untracked(|m| m.note.starts_with("Downloading")) { a.look_models().await }
            sleep(1500).await;
        }
    });
    let m = a.models;
    let size = move || format!("{:.1} GB", m.with(|m| m.vision_mb) as f32 / 1000.0);
    view! {
        <p class="lead">{move || m.with(|m| if !m.vision_supported { "This phone cannot run the AI. Everything in TacCare works without it." } else if m.vision { "The AI is on this phone. It runs here, and nothing it reads leaves the phone." } else { "TacCare works without the AI. With it, the app understands more of what you say, write and photograph." })}</p>
        {move || m.with(|m| !m.note.is_empty()).then(|| view! { <p class="hint" role="status">{m.with(|m| m.note.clone())}</p> })}
        {move || m.with(|m| m.vision_supported && !m.vision).then(|| view! { <button class="confirm" disabled=move || busy.get() on:click=move |_| { busy.set(true); spawn_local(async move { if let Err(e) = call::<Value>("install_vision", json!({})).await { a.error.set(Some(e)); } let _ = busy.try_set(false); a.look_models().await; }) }>{move || if busy.get() { "Downloading".to_string() } else { format!("Download, {}", size()) }}</button><p class="hint">"Needs Wi-Fi. If it stops, it goes on from where it was."</p> })}
        {move || m.with(|m| m.vision_supported && m.vision).then(|| view! { {toggle(a, "Use the AI", |p| p.ai, |p, v| p.ai = v)}{move || a.prefs.with(|p| p.ai).then(|| toggle(a, "Describe photos as they are taken", |p| p.photo_ai, |p, v| p.photo_ai = v))} })}
        <h3>"What it does"</h3>
        <dl class="uses">{[
            ("Notes", "Finds injuries and treatments in what you dictate or write, and asks before adding them."),
            ("ID cards and dog tags", "Reads worn or unusual ones from a picture."),
            ("Chat", "Understands a question however it is put, and finds the guideline that answers it."),
            ("Walk me through", "Works out an answer it has not heard before, and checks it with you."),
            ("Photos", "Suggests what can be seen, for you to confirm."),
            ("Rosters", "Suggests what unknown columns are."),
        ].map(|(k, v)| view! { <div><dt>{k}</dt><dd>{v}</dd></div> })}</dl>
        <p class="hint">"It never decides on care. What to do next and the evacuation category come from written TCCC rules, with or without the AI."</p>
    }
}

#[component]
fn About() -> impl IntoView {
    let a = app();
    let m = a.models;
    view! {
        <p class="lead">"TacCare is in development. Its clinical content has not been reviewed by a clinician. Do not use it on real patients."</p>
        <dl class="read">
            <div><dt>"Version"</dt><dd>{env!("CARGO_PKG_VERSION")}</dd></div>
            <div><dt>"Content"</dt><dd>{content::VERSION}</dd></div>
            <div><dt>"Speech"</dt><dd>{move || if m.with(|m| m.speech) { "Ready, on this phone" } else { "Not installed" }}</dd></div>
            <div><dt>"AI"</dt><dd>{move || m.with(|m| if !m.vision_supported { "Not available on this phone" } else if m.vision { "Gemma 4 E2B, on this phone" } else { "Not installed" })}</dd></div>
            <div><dt>"Memory"</dt><dd>{move || a.boot.with(|b| format!("{:.1} GB", b.ram_mb as f32 / 1024.0))}</dd></div>
        </dl>
    }
}
