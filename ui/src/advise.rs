//! What to do next, how fast the casualty must leave, and what the AI found in notes and
//! photos. The advice is worked out by written rules in `taccare_core::advice`. The AI only
//! fills gaps in what those rules can see, and only after a person agrees.
use crate::{app::*, backend::call, icon, native};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use std::collections::HashSet;
use taccare_core::advice::{self, Advice, Category, Go, Way};
use taccare_core::body::Side;
use taccare_core::api::Quote;
use taccare_core::voice::{self, Need};
use taccare_core::*;

/// Reads notes nobody has read yet, when the person has stopped for a moment.
pub fn reader(a: App) {
    let since = now_ms();
    let fixed: HashSet<&'static str> = finding::Finding::all().map(|f| f.note()).collect();
    spawn_local(async move {
        let mut done = HashSet::<String>::new();
        let mut rest = 0i64;
        loop {
            sleep(1500).await;
            let now = now_ms();
            let busy = a.gate.get_untracked() != Gate::Open || a.fire.get_untracked() || a.mic.get_untracked() != Mic::Off || a.saying.get_untracked().is_some()
                || matches!(a.chat.voice.get_untracked(), crate::chat::Voice::Speaking | crate::chat::Voice::Listening | crate::chat::Voice::Thinking);
            if busy || now < rest || now - a.last_touch.get_value() < 4000 || !a.ai_now() {
                continue;
            }
            let next = a.recs.with_untracked(|r| r.iter().flat_map(|r| { let dead = card::voided(&r.events); r.events.iter().filter(move |e| !dead.contains(e.id.as_str())) }).find_map(|e| match &e.body {
                Body::Note { text } if e.recorded >= since && e.method != Method::Ai && !done.contains(&e.id) && !fixed.contains(text.as_str()) => Some((e.id.clone(), e.casualty.clone(), e.at, text.clone())),
                _ => None,
            }));
            let Some((id, casualty, at, note)) = next else { continue };
            done.insert(id.clone());
            match call::<Vec<ai::Offer>>("ai_note", json!({"note": note})).await {
                Ok(v) => {
                    // Taken back while it was being read.
                    let gone = a.recs.with_untracked(|r| r.iter().find(|r| r.id == casualty).is_none_or(|r| card::voided(&r.events).contains(id.as_str())));
                    if !gone { offer(a, &casualty, at, "note", v) }
                }
                // Too hot or low on battery: leave it alone for a while.
                Err(_) => rest = now_ms() + 120_000,
            }
        }
    });
}

fn card_of(a: App, id: &str) -> Card {
    a.recs.with_untracked(|r| r.iter().find(|r| r.id == id).map(|r| Card::build(&r.events))).unwrap_or_default()
}

pub fn offer(a: App, casualty: &str, at: Ms, from: &'static str, v: Vec<ai::Offer>) {
    let c = card_of(a, casualty);
    a.found.try_update(|f| for o in v {
        if (o.need.is_none() && ai::already(&c, &o.body)) || f.iter().any(|x| x.casualty == casualty && x.offer.body == o.body) {
            continue;
        }
        let id = f.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        f.push(Found { id, casualty: casualty.into(), at, from, offer: o });
    });
}

/// The same tourniquet type as everywhere else.
fn filled(a: App, b: Body) -> Body {
    match b { Body::Tq { limb, action: TqAction::Applied, kind: None } => Body::Tq { limb, action: TqAction::Applied, kind: Some(a.prefs.with_untracked(|p| p.tq_type.clone())) }, b => b }
}
/// A photo shows that a tourniquet is on, not when it went on.
fn source(from: &str, o: &ai::Offer) -> String {
    let words = &o.words;
    if from == "photo" { format!("From a photo: {words}{}", if matches!(o.body, Body::Tq { .. }) && o.hhmm.is_none() { ". The time is when the photo was taken. Set the real one." } else { "" }) } else { format!("Read by the AI in the note: \u{201c}{words}\u{201d}") }
}

/// Into the record, as something the AI read and a person agreed with.
fn take(a: App, f: Found, side: Option<Side>) {
    let why = source(f.from, &f.offer);
    let at = f.offer.hhmm.map_or(f.at, |h| timers::resolve_hhmm(h, f.at, a.offset().unwrap_or(0)));
    let mut i = voice::Item { body: f.offer.body, hhmm: None, ago: None, need: f.offer.need, warn: None, heard: String::new() };
    if let Some(s) = side { voice::set_side(&mut i, s) }
    if let Some(e) = a.event(at, Method::Ai, true, filled(a, i.body)) {
        a.push(vec![Event { casualty: f.casualty, check: Some(why), ..e }]);
    }
    native::buzz(20);
    a.found.update(|v| v.retain(|x| x.id != f.id));
}

/// Confirms entries, and puts what a photo showed on the body as well.
pub fn confirm(a: App, ev: Vec<Event>) {
    let mut out = vec![];
    for e in ev {
        out.extend(a.event(now_ms(), Method::Tap, true, Body::Confirm { target: e.id.clone() }));
        if let Body::PhotoFinding { text, .. } = &e.body {
            let c = card_of(a, &e.casualty);
            let (ask, ready): (Vec<_>, Vec<_>) = photo::to_card(text).into_iter().partition(|o| o.need.is_some());
            offer(a, &e.casualty, e.at, "photo", ask);
            out.extend(ready.into_iter().filter(|o| !ai::already(&c, &o.body)).filter_map(|o| { let why = source("photo", &o); let at = o.hhmm.map_or(e.at, |h| timers::resolve_hhmm(h, e.at, a.offset().unwrap_or(0))); a.event(at, Method::Ai, true, filled(a, o.body)).map(|x| Event { check: Some(why), ..x }) }));
        }
    }
    a.push(out);
}

/// What is worth showing for the casualty on screen, without what was put away.
#[derive(Clone, PartialEq, Default)]
struct Now {
    list: Vec<Advice>,
    evac: Option<Category>,
    worse: Vec<String>,
    found: usize,
}
fn now(a: App) -> Memo<Now> {
    let slow = Memo::new(move |_| a.now.get() / 10_000 * 10_000);
    Memo::new(move |_| {
        let Some(cur) = a.cur.get() else { return Now::default() };
        let role = a.profile.with(|p| p.role.clone());
        let put = a.passed.with(|p| p.iter().filter(|x| x.0 == cur).map(|x| x.1.clone()).collect::<HashSet<_>>());
        a.card.with(|c| if c.closed { Now::default() } else { Now {
            list: advice::next(c, &role, slow.get()).into_iter().filter(|x| !put.contains(&x.key)).collect(),
            evac: advice::raise(c).filter(|k| !put.contains(&evac_key(k))),
            worse: advice::trend(c).into_iter().filter(|t| t.0 == Way::Worse).map(|t| t.1).collect(),
            found: a.found.with(|f| f.iter().filter(|x| x.casualty == cur).count()),
        } })
    })
}
fn evac_key(k: &Category) -> String {
    format!("evac {}", k.value.label())
}
fn pass(a: App, key: String) {
    native::buzz(10);
    if let Some(c) = a.cur.get_untracked() { a.passed.update(|p| p.push((c, key))) }
}

/// One line under the casualty's name: the most urgent thing, and how many more there are.
#[component]
pub fn NextLine() -> impl IntoView {
    let a = app();
    let n = now(a);
    move || {
        let n = n.get();
        let open = move |_| a.sheet.set(Some(Sheet::Next));
        if a.mode.get() == Mode::Chat || n.list.is_empty() && n.evac.is_none() && n.found == 0 {
            return None;
        }
        let urgent = n.list.first().is_some_and(|x| x.level == advice::Level::Now);
        let text = match (n.list.first(), &n.evac) {
            (Some(x), _) if urgent || n.found == 0 => x.title.clone(),
            (_, _) if n.found > 0 => format!("{} found in your notes. Check {}.", n.found, if n.found == 1 { "it" } else { "them" }),
            (Some(x), _) => x.title.clone(),
            (None, _) => "How fast do they need to leave?".into(),
        };
        let more = (n.list.len() + usize::from(n.found > 0)).saturating_sub(1);
        let label = format!("Next: {text}");
        Some(view! {
            <div class="next-line" class:now=urgent>
                <button class="to-do" aria-label=label on:click=open>{icon("next")}<span>{text}</span>{(more > 0).then(|| view! { <em>{format!("+{more}")}</em> })}</button>
                {n.evac.map(|k| view! { <button class="to-evac" aria-label=format!("Suggested evacuation: {}", k.value.label()) on:click=open>{format!("{}?", k.value.label())}</button> })}
            </div>
        })
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// No side is shown while none is known.
fn title(o: &ai::Offer) -> String {
    if o.need == Some(Need::Side) {
        return match &o.body {
            Body::Tq { limb, .. } => format!("Tourniquet: which {}?", if limb.words().ends_with("arm") { "arm" } else { "leg" }),
            Body::Proc { proc, .. } => format!("{}: which side?", proc.label()),
            b => { let d = handoff::describe(b); format!("{}: which side?", d.replace("right ", "").replace("left ", "")) }
        };
    }
    handoff::describe(&o.body).trim_start_matches("Note: ").to_string()
}

/// The whole list, with reasons, sources and one-tap answers.
#[component]
pub fn NextSheet() -> impl IntoView {
    let a = app();
    let n = now(a);
    let cite = move |c: &'static str| move |_| spawn_local(async move { if let Ok(q) = call::<Vec<Quote>>("chat_cited", json!({"cite": c})).await { if !q.is_empty() { a.sheet.set(Some(Sheet::Guide(q))) } } });
    let found = move || { let cur = a.cur.get(); a.found.with(|f| f.iter().filter(|x| Some(&x.casualty) == cur.as_ref()).cloned().collect::<Vec<_>>()) };
    let row = move |x: Advice| {
        let (key, go, go2) = (x.key.clone(), x.go.clone(), x.go.clone());
        let label = match &x.go { Go::Write(_) => "Done", Go::Side(_) => "Done: which side?", Go::Vitals => "Take vitals", Go::Meds(_) => "Choose the dose", Go::Blood => "Record blood", Go::Identity => "Add it", Go::Injured | Go::Limb | Go::Nothing => "" };
        let (injured, limb) = (x.go == Go::Injured, x.go == Go::Limb);
        let away = if matches!(x.go, Go::Nothing) { "OK" } else { "Not now" };
        view! {
            <section class="advice" class:medic=x.medic>
                <h4>{x.title.clone()}</h4>
                <p>{x.why.clone()}</p>
                <button class="src" on:click=cite(x.cite)>{format!("TCCC {}", x.cite)}</button>
                {injured.then(|| view! { <div class="acts four">{[(0, "Just now"), (10, "10 min ago"), (30, "30 min ago"), (60, "1 h ago")].map(|(m, t)| view! { <button class="yes" on:click=move |_| a.record_all(vec![(Some(now_ms() - m * 60_000), Body::InjuryTime)], Method::Tap, true)>{t}</button> })}</div> })}
                {limb.then(|| view! { <div class="acts four">{[body::Limb::RArm, body::Limb::LArm, body::Limb::RLeg, body::Limb::LLeg].map(|l| view! { <button class="yes" on:click=move |_| a.record(filled(a, Body::Tq { limb: l, action: TqAction::Applied, kind: None }))>{capital(l.words())}</button> })}</div> })}
                <div class="acts">
                    {(!matches!(go2, Go::Nothing | Go::Injured | Go::Limb)).then(|| view! { <button class="yes" on:click=move |_| match go.clone() {
                        Go::Write(b) => a.record_all(b.into_iter().map(|b| (None, filled(a, b))).collect(), Method::Tap, true),
                        Go::Side(p) => a.sheet.set(Some(Sheet::Side(p))),
                        Go::Vitals => a.sheet.set(Some(Sheet::Vitals)),
                        Go::Meds(c) => a.sheet.set(Some(Sheet::Meds(Some(c)))),
                        Go::Blood => a.sheet.set(Some(Sheet::Fluids(true))),
                        Go::Identity => a.sheet.set(Some(Sheet::Identity)),
                        Go::Injured | Go::Limb | Go::Nothing => {}
                    }>{label}</button> })}
                    <button on:click=move |_| pass(a, key.clone())>{away}</button>
                </div>
            </section>
        }
    };
    let group = move |l: advice::Level, t: &'static str| move || {
        let v: Vec<Advice> = n.with(|n| n.list.iter().filter(|x| x.level == l).cloned().collect());
        (!v.is_empty()).then(|| view! { <h3>{t}</h3>{v.into_iter().map(row).collect_view()} })
    };
    view! {
        {move || found().into_iter().enumerate().map(|(i, f)| { let (no, yes, l, r) = (f.id, f.clone(), f.clone(), f.clone()); let need = f.offer.need == Some(Need::Side); view! {
            {(i == 0).then(|| view! { <h3>"Is this right?"<small>"Read by the AI. It goes on the card when you say so."</small></h3> })}
            <section class="advice offer">
                <h4>{title(&f.offer)}</h4>
                <p>{format!("\u{201c}{}\u{201d}", f.offer.words)}</p>
                <div class="acts">
                    {if need { view! { <button class="yes" on:click=move |_| take(a, r.clone(), Some(Side::R))>"Right"</button><button class="yes" on:click=move |_| take(a, l.clone(), Some(Side::L))>"Left"</button> }.into_any() } else { view! { <button class="yes" on:click=move |_| take(a, yes.clone(), None)>"Yes"</button> }.into_any() }}
                    <button on:click=move |_| { native::buzz(10); a.found.update(|v| v.retain(|x| x.id != no)) }>"No"</button>
                </div>
            </section>
        } }).collect_view()}
        {move || n.with(|n| n.worse.clone()).into_iter().enumerate().map(|(i, w)| view! { {(i == 0).then(|| view! { <h3>"Getting worse"</h3> })}<p class="worse">{w}</p> }).collect_view()}
        {group(advice::Level::Now, "Do now")}
        {move || n.with(|n| n.evac.clone()).map(|k| { let (key, v) = (evac_key(&k), k.value); view! {
            <h3>"How fast they need to leave"</h3>
            <section class="advice evac-box">
                <h4>{format!("Suggested: {}", v.label())}</h4>
                <p>{format!("The card shows {}.", k.why.join("; "))}</p>
                <button class="src" on:click=cite("Supplement A2")>{format!("{} TCCC Supplement A2", match v { Evac::Urgent | Evac::UrgentSurgical => "Within 2 hours.", Evac::Priority => "Within 4 hours.", _ => "Within 24 hours." })}</button>
                <div class="acts"><button class="yes" on:click=move |_| a.record(Body::Evac { value: v })>{format!("Set {}", v.label())}</button><button on:click=move |_| pass(a, key.clone())>"Not now"</button></div>
            </section>
        } })}
        {group(advice::Level::Next, "Next")}
        {group(advice::Level::Watch, "Keep an eye on")}
        {move || a.card.with(advice::cautions).into_iter().enumerate().map(|(i, w)| view! { {(i == 0).then(|| view! { <h3>"Take care"</h3> })}<p class="worse">{w}</p> }).collect_view()}
        {move || n.with(|n| n.list.is_empty() && n.evac.is_none()).then(|| found().is_empty()).filter(|x| *x).map(|_| view! { <p class="lead">"Nothing on the card calls for a step right now. Keep checking the casualty."</p> })}
        {move || { let cards = a.recs.with(|r| r.iter().map(|r| { let mut c = Card::build(&r.events); c.number = r.number; (r.id.clone(), c) }).collect::<Vec<_>>()); let only: Vec<Card> = cards.iter().map(|c| c.1.clone()).collect(); let o = advice::order(&only); (o.len() > 1).then(|| view! {
            <h3>"Who goes first"</h3>
            <div class="first">{o.into_iter().map(|(i, e, new)| { let (id, c) = cards[i].clone(); view! { <button class=crate::tint(c.number) on:click=move |_| a.cur.set(Some(id.clone()))><b>{c.label()}</b><span>{c.identity.display().unwrap_or_else(|| "Unidentified".into())}</span><small>{match e { None => "No category".to_string(), Some(e) if new => format!("{}?", e.label()), Some(e) => e.label().to_string() }}</small></button> } }).collect_view()}</div>
        }) }}
        <p class="hint">"From the TCCC Guidelines of 01 May 2026 and what is on this card. The same card always gives the same advice. Training use only: no clinician has approved these rules yet."</p>
    }
}
