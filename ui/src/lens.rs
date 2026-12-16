//! Camera: casualty photos, ID and dog tag scanning, QR handoff.
use crate::{app::*, backend::call, icon, mark, native};
use leptos::html::Video;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{json, Value};
use taccare_core::api::{Giving, Line, Seen, Taking};
use taccare_core::card::Card;
use taccare_core::roster::{Grid, Person};
use taccare_core::*;
use wasm_bindgen::prelude::*;

const NO_CAMERA: &str = "The camera is blocked. Allow it for TacCare in the phone's settings.";

fn open_camera(a: App, video: NodeRef<Video>, ready: RwSignal<bool>) {
    Effect::new(move |_| {
        if let Some(v) = video.get() {
            spawn_local(async move {
                match native::cam_start(&v).await {
                    // Closed again before the camera was up: not a fault, but do not leave it running.
                    Ok(()) => if ready.try_set(true).is_some() { native::cam_stop() },
                    Err(_) => if ready.try_get_untracked().is_some() { a.error.set(Some(NO_CAMERA.into())) },
                }
            });
        }
    });
    on_cleanup(native::cam_stop);
}

#[component]
pub fn Camera() -> impl IntoView {
    let a = app();
    let video = NodeRef::<Video>::new();
    let ready = RwSignal::new(false);
    let light = RwSignal::new(false);
    let count = RwSignal::new(0);
    open_camera(a, video, ready);
    let shoot = move |_| {
        let Some(v) = video.get_untracked() else { return };
        let (full, thumb) = (native::cam_shot(&v, 1600, 0.82), native::cam_shot(&v, 240, 0.7));
        native::buzz(30);
        count.update(|c| *c += 1);
        spawn_local(async move {
            if a.cur.get_untracked().is_none() && !a.start_casualty().await {
                return;
            }
            let (id, c) = (new_id(), a.cur.get_untracked());
            match call::<Value>("photo_add", json!({"casualty": c, "id": id, "jpeg": full, "thumb": thumb})).await {
                Ok(_) => a.record(Body::Photo { photo: id }),
                Err(e) => a.error.set(Some(format!("Photo not saved: {e}"))),
            }
        });
    };
    view! {
        <div class="viewer"><video node_ref=video playsinline muted autoplay></video></div>
        <div class="shutter-row">
            <button class="tool" aria-pressed=move || light.get().to_string() on:click=move |_| { light.update(|l| *l = !*l); spawn_local(native::cam_torch(light.get_untracked())) }>"Light"</button>
            <button class="shutter" aria-label="Take photo" disabled=move || !ready.get() on:click=shoot></button>
            <span>{move || match count.get() { 0 => String::new(), 1 => "1 saved".into(), n => format!("{n} saved") }}</span>
        </div>
    }
}

type Shot = (Option<ident::Found>, Vec<String>, String);

/// Barcodes first, then the printed text by fixed rules.
async fn read_shot(shot: String) -> Result<Shot, String> {
    let seen = call::<Seen>("recognize", json!({"jpeg": shot})).await?;
    let lines: Vec<String> = seen.lines.into_iter().map(|l| l.text).collect();
    let found = seen.barcodes.iter().find_map(|b| ident::barcode(b)).or_else(|| ident::from_text(&lines));
    Ok((found, lines, shot))
}

/// Takes a picture of a card or tag. A barcode in view is read without pressing anything.
#[component]
fn IdCamera(got: Callback<Shot>, #[prop(optional)] short: bool) -> impl IntoView {
    let a = app();
    let video = NodeRef::<Video>::new();
    let frame = NodeRef::<leptos::html::Div>::new();
    let (ready, light, busy) = (RwSignal::new(false), RwSignal::new(false), RwSignal::new(false));
    let alive = StoredValue::new(true);
    open_camera(a, video, ready);
    on_cleanup(move || alive.set_value(false));
    let grab = move |max: u32| { let (v, f) = (video.try_get_untracked()??, frame.try_get_untracked()??); Some(native::cam_crop(&v, &f, max, 0.9)) };
    let finish = move |s: Shot| if alive.try_get_value() == Some(true) {
        alive.set_value(false);
        native::buzz(40);
        native::cam_stop();
        got.run(s);
    };
    spawn_local(async move {
        while alive.try_get_value() == Some(true) {
            sleep(450).await;
            if ready.try_get_untracked() != Some(true) || busy.try_get_untracked() != Some(false) { continue }
            let Some(shot) = grab(1400) else { continue };
            match read_shot(shot).await {
                Ok(s) if s.0.as_ref().is_some_and(|f| f.strong) => return finish(s),
                Ok(_) => {}
                Err(_) => return,
            }
        }
    });
    let read = move |shot: String| spawn_local(async move {
        match read_shot(shot).await {
            Ok(s) => finish(s),
            Err(e) => { let _ = busy.try_set(false); a.error.set(Some(e)) }
        }
    });
    let shoot = move |_| if let Some(shot) = grab(1800) { native::buzz(30); busy.set(true); read(shot) };
    let file = move |e: web_sys::Event| {
        let input: web_sys::HtmlInputElement = event_target(&e);
        let Some(f) = input.files().and_then(|f| f.get(0)) else { return };
        busy.set(true);
        spawn_local(async move {
            let b = native::file_b64(&f).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            match native::shrink(&b, &f.type_(), 1800, 0.9).await.ok().and_then(|v| v.as_string()) {
                Some(shot) => read(shot),
                None => { let _ = busy.try_set(false); a.error.set(Some("That picture could not be opened.".into())) }
            }
        });
    };
    view! {
        <div class="viewer id" class:short=short class:busy=move || busy.get()><video node_ref=video playsinline muted autoplay></video><div class="frame" node_ref=frame aria-hidden="true"></div></div>
        <p class="lead center" role="status">{move || if busy.get() { "Reading it" } else { "Fit the whole card or tag in the frame, then take the picture." }}</p>
        <div class="shutter-row">
            <button class="tool" aria-pressed=move || light.get().to_string() on:click=move |_| { light.update(|l| *l = !*l); spawn_local(native::cam_torch(light.get_untracked())) }>"Light"</button>
            <button class="shutter" aria-label="Take the picture" disabled=move || !ready.get() || busy.get() on:click=shoot></button>
            <label class="tool pick-file">"Photos"<input type="file" accept="image/*" aria-label="Use a saved picture" on:change=file/></label>
        </div>
    }
}

/// The user's own card or dog tags, for the sign-up form. The picture is not kept.
#[component]
pub fn ScanMe(done: Callback<Identity>, close: Callback<()>) -> impl IntoView {
    let a = app();
    let note = RwSignal::new(String::new());
    let round = RwSignal::new(0);
    let got = Callback::new(move |s: Shot| {
        if let (Some(f), true) = (&s.0, s.0.as_ref().is_some_and(|f| f.strong) || !a.ai_now()) { return done.run(f.identity.clone()) }
        if !a.ai_now() { note.set("Nothing could be read. Move closer, with more light, and no glare.".into()); return round.update(|r| *r += 1) }
        note.set("Reading it".into());
        spawn_local(async move {
            let r = call::<Option<ai::IdRead>>("ai_id", json!({"jpeg": s.2, "lines": s.1})).await.ok().flatten().map(|r| r.identity).or(s.0.map(|f| f.identity));
            match r { Some(i) => { done.try_run(i); } None => { let _ = note.try_set("Nothing could be read. Move closer, with more light, and no glare.".into()); let _ = round.try_update(|r| *r += 1); } }
        });
    });
    view! {
        {move || { round.get(); view! { <IdCamera got=got short=true/> } }}
        <p class="hint" role="status">{move || note.get()}</p>
        <p class="hint">"A barcode is read by itself. The picture is not kept."</p>
        <button class="wide plain" on:click=move |_| close.run(())>"Type it instead"</button>
    }
}

/// Puts an identity on a casualty: the one that is open, or a new one.
fn put_on(a: App, id: Identity, fresh: bool, method: Method) {
    native::buzz(30);
    spawn_local(async move {
        if (fresh || a.cur.get_untracked().is_none()) && !a.start_casualty().await { return }
        a.record_all(vec![(None, Body::Identity { id })], method, true);
        a.sheet.set(None);
    });
}

/// A picture of a card, barcode or dog tag, then: is this person already here, on the
/// roster, or new? Nobody says which kind of ID it is.
#[component]
pub fn Scan() -> impl IntoView {
    let a = app();
    let found = RwSignal::new(None::<(ai::IdRead, String)>);
    let thinking = RwSignal::new(false);
    let touched = StoredValue::new(false);
    let ok = RwSignal::new(false);
    let got = Callback::new(move |(f, lines, shot): Shot| {
        let first = f.map(|f| ai::IdRead { identity: f.identity, source: f.source, strong: f.strong, ..Default::default() }).unwrap_or_default();
        let sure = first.strong;
        ok.set(false);
        touched.set_value(false);
        found.set(Some((first, shot.clone())));
        // A barcode cannot be read better. Print and stamped metal can.
        if sure || !a.ai_now() { return }
        thinking.set(true);
        spawn_local(async move {
            let r = call::<Option<ai::IdRead>>("ai_id", json!({"jpeg": shot, "lines": lines})).await;
            if thinking.try_set(false).is_some() { return }
            // Not over something the person has typed, or a newer picture.
            let same = found.try_with_untracked(|f| f.as_ref().is_some_and(|f| f.1 == shot)) == Some(true);
            match r {
                Ok(Some(r)) if same && touched.try_get_value() == Some(false) => { native::buzz(20); found.set(Some((r, shot))) }
                Err(e) if same => a.toast.set(Some(Toast { text: e, ids: vec![], until: now_ms() + 6000, ask_avpu: false })),
                _ => {}
            }
        });
    });
    let who = Memo::new(move |_| found.with(|f| f.as_ref().map(|f| f.0.identity.clone()).unwrap_or_default()));
    let here = Memo::new(move |_| { let v = crate::find::cards(a); let only: Vec<Card> = v.iter().map(|x| x.1.clone()).collect(); taccare_core::find::matches(&only, &who.get()).into_iter().map(|(i, s, w)| (v[i].0.clone(), v[i].1.clone(), s, w)).collect::<Vec<_>>() });
    let roster = Memo::new(move |_| { let id = who.get(); let mut v: Vec<(taccare_core::find::Same, String, Person)> = a.rosters.with(|r| r.iter().flat_map(|r| &r.people).filter_map(|p| taccare_core::find::same(&p.identity, &id).map(|(s, w)| (s, w, p.clone()))).collect()); v.sort_by_key(|x| x.0); v.truncate(6); v });
    let field = move |label: &'static str, key: &'static str, get: fn(&Identity) -> Option<String>, put: fn(&mut Identity, Option<String>), digits: bool| view! {
        <label class="field" class:unsure=move || found.with(|f| f.as_ref().is_some_and(|f| f.0.check.iter().any(|c| c == key)))>
            <span>{label}{move || found.with(|f| f.as_ref().is_some_and(|f| f.0.check.iter().any(|c| c == key))).then(|| view! { <em>"Check this"</em> })}</span>
            <input type="text" autocomplete="off" inputmode=if digits { "numeric" } else { "text" } prop:value=move || get(&who.get()).unwrap_or_default() on:change=move |e| {
                let v = event_target_value(&e).trim().to_uppercase();
                touched.set_value(true);
                found.update(|f| if let Some(f) = f { put(&mut f.0.identity, (!v.is_empty()).then_some(v)); f.0.check.retain(|c| c != key) });
            }/>
        </label>
    };
    // What goes on the card. Blood type and allergies only with a person's word for them.
    let use_it = move || { let mut i = who.get_untracked(); if !ok.get_untracked() { i.blood = None; i.allergies = None } i };
    view! {
        {move || found.with(Option::is_none).then(|| view! { <IdCamera got=got/> })}
        {move || found.with(Option::is_some).then(|| view! {
            <img class="crop id" src=move || found.with(|f| f.as_ref().map(|f| format!("data:image/jpeg;base64,{}", f.1)).unwrap_or_default()) alt="The card or tag in the picture"/>
            <p class="reading" role="status" class:on=move || thinking.get()>{move || if thinking.get() { "The AI is reading it too".to_string() } else if who.with(Identity::is_empty) { "Nothing could be read. Type it here, or take another picture: closer, more light, no glare.".into() } else { format!("Read from: {}", found.with(|f| f.as_ref().map(|f| f.0.source.clone()).unwrap_or_default())) }}</p>
            {move || { let h = here.get(); (!h.is_empty()).then(|| { let sure = h.iter().filter(|x| x.2 == taccare_core::find::Same::Yes).count(); view! {
                <h3>{if sure > 1 { format!("{sure} records for this person") } else if sure == 1 { "Already on this phone".into() } else { "May already be on this phone".into() }}</h3>
                <div class="records">{h.into_iter().take(8).map(|(id, c, _, w)| view! { <crate::find::RecordRow id=id c=c why=Some(w)/> }).collect_view()}</div>
            } }) }}
            {move || { let r = roster.get(); (!r.is_empty()).then(|| view! {
                <h3>"On your roster"<small>"Brings the unit, blood type and allergies with it"</small></h3>
                <div class="people">{r.into_iter().map(|(_, w, p)| { let i = p.identity.clone(); view! { <button class="person" on:click=move |_| { let named = a.card.with_untracked(|c| !c.identity.is_empty() && taccare_core::find::same(&c.identity, &i).is_none()); put_on(a, i.clone(), named, Method::Scan) }><b>{p.identity.display().unwrap_or_default()}</b><small>{[Some(w), p.identity.unit.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ")}</small></button> } }).collect_view()}</div>
            }) }}
            <h3>"What it says"</h3>
            <div class="pair">
                {field("Last name", "last", |i| i.last.clone(), |i, v| i.last = v, false)}
                {field("First name", "first", |i| i.first.clone(), |i, v| i.first = v, false)}
                <div class="span2">{field("DoD ID number", "dod_id", |i| i.dod_id.clone(), |i, v| i.dod_id = v.map(|v| v.chars().filter(char::is_ascii_digit).collect::<String>()).filter(|v| !v.is_empty()), true)}</div>
                {field("Last 4", "last4", |i| i.last4.clone(), |i, v| i.last4 = v.map(|v| v.chars().filter(char::is_ascii_digit).take(4).collect::<String>()).filter(|v| v.len() == 4), true)}
                {field("Rank", "rank", |i| i.rank.clone(), |i, v| i.rank = v, false)}
            </div>
            {move || { let i = who.get(); let more: Vec<String> = [i.mi.map(|m| format!("MI {m}")), i.service, i.sex.map(|s| if s == "M" { "Male".into() } else { "Female".to_string() }), i.unit].into_iter().flatten().collect(); (!more.is_empty()).then(|| view! { <p class="hint">{more.join(", ")}</p> }) }}
            {move || { let i = who.get(); let v: Vec<String> = [i.blood.map(|b| format!("blood type {b}")), i.allergies.map(|a| format!("allergies: {a}"))].into_iter().flatten().collect(); (!v.is_empty()).then(|| { let t = v.join(", "); mark(format!("The picture says {t}"), move || if ok.get() { "on" } else { "" }, move || ok.update(|o| *o = !*o)) }) }}
            {move || {
                let i = who.get();
                let none = i.is_empty();
                // The open casualty: nobody yet, this person, or someone else.
                let (label, named) = a.card.with(|c| (c.label(), !c.identity.is_empty()));
                let open = a.cur.get().is_some();
                let same = open && named && a.card.with(|c| taccare_core::find::same(&c.identity, &i).is_some());
                let known = here.with(|h| h.iter().any(|x| x.2 == taccare_core::find::Same::Yes));
                let put = move |fresh: bool| move |_| put_on(a, use_it(), fresh, Method::Scan);
                view! {
                    {(open && (!named || same)).then(|| view! { <button class="confirm" disabled=none on:click=put(false)>{if same { format!("Add to {label}") } else { format!("Put this name on {label}") }}</button> })}
                    {(!open || named && !same).then(|| view! { <button class=if known { "wide" } else { "confirm" } disabled=none on:click=put(true)>"Start a casualty with this name"</button> })}
                    {(open && !named).then(|| view! { <button class="wide plain" disabled=none on:click=put(true)>"Start a new casualty instead"</button> })}
                    {(open && named && !same).then(|| view! { <p class="hint">{format!("{label} has a different name. To change it, open {label} and tap the name.")}</p> })}
                }
            }}
            <button class="wide plain" on:click=move |_| { thinking.set(false); found.set(None) }>"Take another picture"</button>
        })}
    }
}

#[component]
pub fn Thumb(id: String) -> impl IntoView {
    let src = RwSignal::new(String::new());
    spawn_local(async move {
        if let Ok(b) = call::<String>("photo_get", json!({"id": id, "thumb": true})).await {
            let _ = src.try_set(format!("data:image/jpeg;base64,{b}"));
        }
    });
    view! { <img src=move || src.get() alt="Casualty photo"/> }
}

#[component]
pub fn PhotoSheet(id: String) -> impl IntoView {
    let a = app();
    let src = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let pid = id.clone();
    spawn_local({ let id = id.clone(); async move {
        match call::<String>("photo_get", json!({"id": id, "thumb": false})).await {
            Ok(b) => src.set(format!("data:image/jpeg;base64,{b}")),
            Err(e) => note.set(e),
        }
    } });
    let again = id.clone();
    view! {
        <img class="full-photo" src=move || src.get() alt="Casualty photo"/>
        <p class="hint">{move || note.get()}</p>
        {move || a.card.with(|c| c.findings.iter().filter(|f| f.1 == pid).cloned().collect::<Vec<_>>()).into_iter().map(|(e, _, t, ok)| view! { <button class="tr" class:unsure=!ok on:click=move |_| a.sheet.set(Some(Sheet::Entry(e.clone())))><span>{t}</span></button> }).collect_view()}
        <button class="wide plain" on:click=move |_| { let (id, c) = (again.clone(), a.cur.get_untracked()); note.set("Looking at the photo".into()); spawn_local(async move { match call::<String>("describe_photo", json!({"casualty": c, "id": id})).await { Ok(t) => note.set(t), Err(e) => note.set(e) } }) }>"Describe this photo"</button>
    }
}

/// Suggestions from the photo model arrive whenever it finishes. Nothing waits for them.
pub fn listen_findings(a: App) {
    let f = Closure::<dyn Fn(JsValue)>::new(move |v: JsValue| {
        let Ok(v) = serde_wasm_bindgen::from_value::<Value>(v) else { return };
        let (Some(c), Ok(items)) = (v["casualty"].as_str(), serde_json::from_value::<Vec<Body>>(v["items"].clone())) else { return };
        if a.gate.get_untracked() != Gate::Open {
            return;
        }
        let device = a.boot.with_untracked(|b| b.device.clone());
        let author = a.author();
        let at = v["at"].as_i64().unwrap_or_else(now_ms);
        a.push(items.into_iter().map(|body| Event { id: new_id(), casualty: c.into(), at, recorded: now_ms(), author: author.clone(), device: device.clone(), method: Method::Photo, confirmed: false, check: None, body }).collect());
    });
    spawn_local(async move {
        native::listen("photo-findings", f.as_ref().unchecked_ref()).await;
        f.forget();
    });
}

#[component]
pub fn Handoff() -> impl IntoView {
    let a = app();
    let tab = RwSignal::new("phone");
    let frame = Memo::new(move |_| a.now.get() / 1000);
    let frames = StoredValue::new(a.recs.with_untracked(|r| r.iter().find(|r| Some(&r.id) == a.cur.get_untracked().as_ref()).map(|r| handoff::pack(&r.events)).unwrap_or_default()));
    view! {
        <div class="seg">{[("phone", "Phone"), ("mist", "MIST"), ("paper", "Paper"), ("pdf", "PDF"), ("qr", "QR only")].map(|(k, t)| view! { <button class:on=move || tab.get() == k on:click=move |_| tab.set(k)>{t}</button> })}</div>
        {move || match tab.get() {
            "phone" => view! { <Give/> }.into_any(),
            "mist" => view! { <dl class="mist">{a.card.with(|c| handoff::mist(c, a.offset())).into_iter().map(|(k, v)| view! { <div><dt>{k}</dt><dd>{v}</dd></div> }).collect_view()}</dl> }.into_any(),
            "qr" => view! {
                <p class="lead">"For when Bluetooth must stay off. On the other phone, tap Receive a casualty and point it here. Photos are not included, and anyone who can see this code can read it."</p>
                {move || { let n = frames.with_value(|f| f.len()).max(1); let i = frame.get() as usize % n; frames.with_value(|f| f.get(i).and_then(|t| handoff::qr(t))).map(|q| view! { {qr_svg(q)}<p class="hint">{format!("Code {} of {n}. Keep both phones still.", i + 1)}</p> }) }}
            }.into_any(),
            "paper" => view! { <Paper/> }.into_any(),
            _ => view! { <p class="lead">"A filled DD Form 1380 layout, marked CUI."</p><button class="confirm" on:click=move |_| a.send("export_pdf", json!({"casualty": a.cur.get_untracked(), "offset": a.offset()}))>"Create PDF"</button> }.into_any(),
        }}
    }
}

fn qr_svg((s, d): (i32, String)) -> impl IntoView {
    view! { <svg class="qr" viewBox=format!("-3 -3 {} {}", s + 6, s + 6) role="img" aria-label="Handoff code"><rect x="-3" y="-3" width=s + 6 height=s + 6 fill="#fff"/><path d=d fill="#000"/></svg> }
}

/// What stops Bluetooth, in words, with a way to try again.
#[component]
fn NoRadio(#[prop(into)] state: String, error: Option<String>, again: Callback<()>) -> impl IntoView {
    let t = error.unwrap_or_else(|| match state.as_str() {
        "off" => "Bluetooth is off. Turn it on, then try again.",
        "denied" => "TacCare may not use Bluetooth. In the phone's settings, allow Nearby devices for TacCare.",
        _ => "This phone has no Bluetooth that TacCare can use. Use a QR code instead.",
    }.to_string());
    view! { <div class="unclear" role="alert"><b>{t}</b></div><button class="confirm" on:click=move |_| again.run(())>"Try again"</button> }
}

/// Everything another phone needs, on one screen: a code to scan, a tap, or a number to type.
#[component]
fn Give() -> impl IntoView {
    let a = app();
    let all = RwSignal::new(false);
    let g = RwSignal::new(Giving { state: "starting".into(), ..Default::default() });
    let open = a.recs.with_untracked(|r| r.iter().filter(|r| !Card::build(&r.events).closed).count());
    let alive = StoredValue::new(true);
    let start = Callback::new(move |()| {
        let ids: Vec<String> = if all.get_untracked() { a.recs.with_untracked(|r| r.iter().filter(|r| !Card::build(&r.events).closed).map(|r| r.id.clone()).collect()) } else { a.cur.get_untracked().into_iter().collect() };
        g.set(Giving { state: "starting".into(), ..Default::default() });
        spawn_local(async move {
            if let Err(e) = call::<()>("give_start", json!({"casualties": ids})).await {
                let _ = g.try_set(Giving { state: "failed".into(), error: Some(e), ..Default::default() });
            }
        });
    });
    start.run(());
    on_cleanup(move || { alive.set_value(false); a.send("link_stop", json!({})); });
    spawn_local(async move {
        let mut had = 0;
        while alive.try_get_value() == Some(true) {
            sleep(500).await;
            let Ok(n) = call::<Giving>("give_state", json!({})).await else { continue };
            let done = n.takers.iter().filter(|t| t.done).count();
            if done > had {
                native::buzz(60);
                a.reload().await;
            }
            had = done;
            if alive.try_get_value() == Some(true) && !n.state.is_empty() && g.with_untracked(|g| *g != n && g.error.is_none() | (n.state == "ready")) { g.set(n); }
        }
    });
    let ticket = Memo::new(move |_| g.with(|g| g.ticket.clone()));
    view! {
        {(open > 1).then(|| view! { <div class="seg two">
            <button class:on=move || !all.get() on:click=move |_| if all.get_untracked() { all.set(false); start.run(()) }>"This casualty"</button>
            <button class:on=move || all.get() on:click=move |_| if !all.get_untracked() { all.set(true); start.run(()) }>{format!("All {open} open")}</button>
        </div> })}
        {move || { let (state, error) = g.with(|g| (g.state.clone(), g.error.clone())); match state.as_str() {
            "starting" => view! { <p class="lead" role="status">"Turning on Bluetooth"</p> }.into_any(),
            "ready" => ().into_any(),
            _ => view! { <NoRadio state=state error=error again=start/> }.into_any(),
        }}}
        {move || (g.with(|g| g.state == "ready")).then(|| view! {
            <p class="lead center">{move || if g.with(|g| g.nfc) { "On the other phone, tap Receive. Then scan this, or hold the phones back to back." } else { "On the other phone, tap Receive. Then scan this." }}</p>
            {move || handoff::qr(&ticket.get()).map(qr_svg)}
            <div class="or-code"><span>"Cannot scan? Pick "<b>{move || g.with(|g| g.name.clone())}</b>" there and type"</span><b class="code">{move || g.with(|g| format!("{} {}", g.code.get(..3).unwrap_or(""), g.code.get(3..).unwrap_or("")))}</b></div>
            {move || g.with(|g| g.error.clone()).map(|e| view! { <p class="need" role="alert">{e}</p> })}
            <div class="takers" aria-live="polite">{move || g.with(|g| g.takers.clone()).into_iter().map(|t| view! { <div class="taker" class:done=t.done class:failed=t.failed>{t.done.then(|| icon("check"))}<b>{t.name}</b><span>{t.words}</span></div> }).collect_view()}</div>
        })}
    }
}

/// Large text in form order, for writing onto the card that stays with the casualty.
#[component]
fn Paper() -> impl IntoView {
    let a = app();
    let c = a.card.get_untracked();
    let i = &c.identity;
    let t = |ms| a.time(ms);
    let mut rows: Vec<(String, String)> = vec![
        ("Battle roster #".into(), i.battle_roster().unwrap_or_default()),
        ("Evac".into(), c.evac.map(|e| e.card_box().to_string()).unwrap_or_default()),
        ("Name".into(), i.display().unwrap_or_default()),
        ("Last 4".into(), i.last4.clone().unwrap_or_default()),
        ("Sex".into(), i.sex.clone().unwrap_or_default()),
        ("Date".into(), timers::form_date(c.injury_time.unwrap_or(c.created), a.offset())),
        ("Time".into(), c.injury_time.map(t).unwrap_or_default()),
        ("Service, unit".into(), [i.service.clone(), i.unit.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ")),
        ("Allergies".into(), i.allergies.clone().unwrap_or_default()),
        ("Mechanism".into(), c.mechanisms.iter().map(|m| m.label()).collect::<Vec<_>>().join(", ")),
        ("Injuries".into(), c.wounds.iter().map(|w| format!("{} {}", w.kind.clone().unwrap_or_default(), w.region.label())).collect::<Vec<_>>().join(", ")),
    ];
    rows.extend(c.tqs.iter().map(|(l, q)| (format!("TQ {}", l.label()), format!("{} {}", q.kind.clone().unwrap_or_default(), t(q.applied)))));
    rows.extend(c.vitals.iter().rev().take(4).rev().map(|(_, at, v, _)| (format!("Signs {}", t(*at)), handoff::describe(&Body::Vitals { v: v.clone() }).replace("Vitals: ", ""))));
    rows.extend(c.procs.iter().map(|p| (p.proc.label().to_string(), format!("{} {}", p.region.map(|r| r.label()).unwrap_or(""), t(p.at)))));
    rows.extend(c.fluids.iter().map(|f| (f.name.clone(), format!("{} {} {}", f.volume_ml.map(|v| format!("{v} ml")).unwrap_or_default(), f.route.clone().unwrap_or_default(), t(f.at)))));
    rows.extend(c.meds.iter().map(|m| (m.name.clone(), format!("{} {}", m.dose_text(), t(m.at)))));
    rows.extend(c.notes.iter().map(|n| ("Note".to_string(), n.2.clone())));
    view! { <dl class="paper">{rows.into_iter().map(|(k, v)| view! { <div><dt>{k}</dt><dd>{if v.trim().is_empty() { "blank".to_string() } else { v }}</dd></div> }).collect_view()}</dl> }
}

#[component]
pub fn Receive() -> impl IntoView {
    let a = app();
    let video = NodeRef::<Video>::new();
    let ready = RwSignal::new(false);
    let got = RwSignal::new((0usize, 0usize));
    let t = RwSignal::new(Taking { state: "starting".into(), ..Default::default() });
    let pick = RwSignal::new(None::<(u32, String)>);
    let code = RwSignal::new(String::new());
    let alive = StoredValue::new(true);
    open_camera(a, video, ready);
    let start = Callback::new(move |()| {
        t.set(Taking { state: "starting".into(), ..Default::default() });
        spawn_local(async move {
            if let Err(e) = call::<()>("take_start", json!({})).await {
                let _ = t.try_set(Taking { state: "failed".into(), error: Some(e), ..Default::default() });
            }
        });
    });
    start.run(());
    on_cleanup(move || { alive.set_value(false); a.send("link_stop", json!({})); });
    let finish = move |id: String| async move {
        native::buzz(60);
        a.reload().await;
        a.cur.set(Some(id));
        a.side.set(0);
        a.mode.set(Mode::Card);
        a.sheet.set(None);
    };
    // The camera: a hand-off code, or the older kind that carries the record itself.
    spawn_local(async move {
        let mut r = handoff::Receiver::default();
        while alive.try_get_value() == Some(true) {
            sleep(200).await;
            if t.try_with_untracked(|t| t.busy.is_some()) != Some(false) { continue }
            let Some(v) = video.try_get_untracked().flatten().filter(|_| ready.get_untracked()) else { continue };
            let Ok(seen) = call::<Seen>("recognize", json!({"jpeg": native::cam_shot(&v, 1280, 0.8), "codes": true})).await else { break };
            for b in seen.barcodes {
                if b.starts_with("TC2/") {
                    native::buzz(30);
                    let _ = call::<()>("take_join", json!({"ticket": b})).await;
                    sleep(900).await;
                } else if let Some(p) = r.add(&b) {
                    let _ = got.try_set(p);
                }
            }
            if let Some(ev) = r.finish() {
                match call::<taccare_core::api::Rec>("merge", json!({"events": ev})).await {
                    Ok(rec) => finish(rec.id).await,
                    Err(e) => a.error.set(Some(e)),
                }
                break;
            }
        }
    });
    spawn_local(async move {
        while alive.try_get_value() == Some(true) {
            sleep(400).await;
            let Ok(n) = call::<Taking>("take_state", json!({})).await else { continue };
            if alive.try_get_value() != Some(true) { break }
            if let Some(id) = n.done.first() {
                let k = n.done.len();
                a.toast.set(Some(Toast { text: if k == 1 { "Casualty received".into() } else { format!("{k} casualties received") }, ids: vec![], until: now_ms() + 5000, ask_avpu: false }));
                finish(id.clone()).await;
                break;
            }
            if !n.state.is_empty() && t.with_untracked(|t| *t != n) {
                if n.error.is_some() && t.with_untracked(|t| t.error.is_none()) { native::buzz(90); code.set(String::new()); }
                t.set(n);
            }
        }
    });
    let key = move |d: char| {
        if code.with_untracked(|c| c.len() < 6) { code.update(|c| c.push(d)); }
        if code.with_untracked(|c| c.len() == 6) {
            let (tag, c) = (pick.get_untracked().map(|p| p.0), code.get_untracked());
            spawn_local(async move { if let Err(e) = call::<()>("take_join", json!({"tag": tag, "code": c})).await { a.error.set(Some(e)); } });
        }
    };
    view! {
        <div class="viewer guide short" class:gone=move || pick.with(Option::is_some)><video node_ref=video playsinline muted autoplay></video></div>
        {move || t.with(|t| t.busy.clone()).map(|b| view! { <div class="taker live" role="status"><b>{b}</b><span>"Keep the phones close"</span></div> })}
        {move || t.with(|t| t.error.clone().filter(|_| t.state == "ready")).map(|e| view! { <p class="need" role="alert">{e}</p> })}
        {move || (t.with(|t| t.busy.is_none()) && pick.with(Option::is_none)).then(|| view! {
            <p class="lead center" role="status">{move || match got.get() { (_, 0) if t.with(|t| t.nfc) => "Point at the code on the other phone, or hold the phones back to back.".to_string(), (_, 0) => "Point at the code on the other phone.".into(), (n, k) => format!("{n} of {k} codes read") }}</p>
            {move || { let (state, error) = t.with(|t| (t.state.clone(), t.error.clone())); (!matches!(state.as_str(), "ready" | "starting")).then(|| view! { <NoRadio state=state error=error again=start/> }) }}
            {move || (t.with(|t| t.state == "ready")).then(|| view! {
                <h3>"Or pick a phone nearby"</h3>
                <div class="list">{move || { let near = t.with(|t| t.near.clone()); if near.is_empty() { view! { <p class="hint">"None yet. On the other phone, open the casualty and tap Hand off."</p> }.into_any() } else { near.into_iter().map(|p| { let n = p.1.clone(); view! { <button on:click=move |_| { code.set(String::new()); pick.set(Some(p.clone())) }>{icon("receive")}<span>{n}<small>"Type the code on its screen"</small></span></button> } }).collect_view().into_any() } }}</div>
            })}
        })}
        {move || pick.get().filter(|_| t.with(|t| t.busy.is_none())).map(|(_, n)| view! {
            <p class="lead center">"Type the 6 digits shown on "<b>{n}</b></p>
            <div class="code big" aria-live="polite">{move || { let c = code.get(); format!("{c:\u{2013}<6}") }}</div>
            <div class="keys">{"123456789".chars().map(|d| view! { <button on:click=move |_| key(d)>{d.to_string()}</button> }).collect_view()}
                <button class="fn" on:click=move |_| pick.set(None)>"Back"</button><button on:click=move |_| key('0')>"0"</button><button class="fn" on:click=move |_| code.update(|c| { c.pop(); })>"Delete"</button></div>
        })}
    }
}

/// A photo or PDF page to rows and columns, using where each piece of text sits.
pub async fn read_table(b64: &str, mime: &str) -> Result<Grid, String> {
    let seen = if mime.starts_with("image/") {
        let shot = native::shrink(b64, mime, 2400, 0.9).await.ok().and_then(|v| v.as_string()).ok_or("That picture could not be opened.")?;
        call::<Seen>("recognize", json!({"jpeg": shot})).await?
    } else {
        call::<Seen>("read_pdf", json!({"pdf": b64})).await?
    };
    if seen.lines.is_empty() {
        return Err("No text was found. Try a sharper, straighter picture.".into());
    }
    Ok(grid(seen.lines))
}

/// Rows by height, columns by the gaps that run down the page.
pub fn grid(lines: Vec<Line>) -> Grid {
    taccare_core::roster::grid_from_boxes(&lines)
}
