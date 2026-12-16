//! Panels that open over the card: one job each, closed by the same button.
use crate::{app::*, body_view, icon, lens, mark, native, people, pick::{self, PickField}, settings};
use leptos::prelude::*;
use taccare_core::body::{Region, Side};
use taccare_core::content::*;
use crate::talk::Dictate;
use taccare_core::spoken::Say;
use taccare_core::timers::resolve_hhmm;
use taccare_core::*;

#[component]
pub fn SheetHost(sheet: Sheet) -> impl IntoView {
    let a = app();
    let close = move |_| { native::cam_stop(); a.sheet.set(None) };
    let title = match &sheet {
        Sheet::Region(r, _) => r.label().to_string(),
        Sheet::Step(s) => s.label().into(),
        Sheet::Entry(_) => "Entry".into(),
        Sheet::Vitals => "Vitals".into(),
        Sheet::Meds(_) => "Medication".into(),
        Sheet::Fluids(b) => if *b { "Blood product" } else { "Fluid" }.into(),
        Sheet::Side(p) => format!("{}: which side?", p.label()),
        Sheet::Identity => "Who is this?".into(),
        Sheet::Scan => "Scan ID card or dog tag".into(),
        Sheet::Camera => "Photo".into(),
        Sheet::Photo(_) => "Photo".into(),
        Sheet::Timeline => "Timeline".into(),
        Sheet::Handoff => "Hand off".into(),
        Sheet::Receive => "Receive a casualty".into(),
        Sheet::Roster => "Unit roster".into(),
        Sheet::Settings => "Settings".into(),
        Sheet::Menu => "Menu".into(),
        Sheet::Guide(_) => "The guideline".into(),
        Sheet::Voice => "Listening and speaking".into(),
        Sheet::Next => "What to do next".into(),
        Sheet::Find(_) => "Find a record".into(),
    };
    let full = matches!(sheet, Sheet::Camera | Sheet::Scan | Sheet::Roster | Sheet::Settings | Sheet::Handoff | Sheet::Receive | Sheet::Photo(_) | Sheet::Next | Sheet::Find(_));
    let sensitive = matches!(sheet, Sheet::Find(_) | Sheet::Identity | Sheet::Roster | Sheet::Handoff | Sheet::Timeline | Sheet::Photo(_));
    view! {
        <div class="veil" on:click=close></div>
        <section class="sheet" class:full=full role="dialog" aria-modal="true" aria-label=title.clone()>
            {sensitive.then(|| view! { <p class="cui">"CUI when filled in"</p> })}
            <header><h2>{title.clone()}</h2><button class="tool" aria-label="Close" on:click=close>{icon("close")}</button></header>
            <div class="sheet-body">
                {match sheet {
                    Sheet::Region(r, v) => view! { <body_view::RegionSheet region=r view=v/> }.into_any(),
                    Sheet::Step(s) => view! { <body_view::StepSheet step=s/> }.into_any(),
                    Sheet::Entry(id) => view! { <Entry id=id/> }.into_any(),
                    Sheet::Vitals => view! { <VitalsPad/> }.into_any(),
                    Sheet::Meds(c) => view! { <Meds class=c/> }.into_any(),
                    Sheet::Fluids(b) => view! { <Fluids blood=b/> }.into_any(),
                    Sheet::Side(p) => view! { <SidePick proc=p/> }.into_any(),
                    Sheet::Identity => view! { <people::Identify/> }.into_any(),
                    Sheet::Scan => view! { <lens::Scan/> }.into_any(),
                    Sheet::Camera => view! { <lens::Camera/> }.into_any(),
                    Sheet::Photo(id) => view! { <lens::PhotoSheet id=id/> }.into_any(),
                    Sheet::Timeline => view! { <Timeline/> }.into_any(),
                    Sheet::Handoff => view! { <lens::Handoff/> }.into_any(),
                    Sheet::Receive => view! { <lens::Receive/> }.into_any(),
                    Sheet::Roster => view! { <people::RosterSheet/> }.into_any(),
                    Sheet::Settings => view! { <settings::Settings/> }.into_any(),
                    Sheet::Menu => view! { <Menu/> }.into_any(),
                    Sheet::Guide(q) => view! { <crate::chat::Guide quotes=q/> }.into_any(),
                    Sheet::Voice => view! { <crate::chat::VoiceSheet/> }.into_any(),
                    Sheet::Next => view! { <crate::advise::NextSheet/> }.into_any(),
                    Sheet::Find(q) => view! { <crate::find::FindSheet query=q/> }.into_any(),
                }}
            </div>
        </section>
    }
}

pub fn pill_pack() -> Vec<(Option<Ms>, Body)> {
    PILL_PACK.iter().map(|p| (None, med(p))).collect()
}
fn class_of(name: &str) -> MedClass {
    OTHER_MEDS.iter().chain(DRUG_NAMES).find(|d| d.0 == name).map(|d| d.1).or_else(|| MEDS.iter().find(|m| m.name == name).map(|m| m.class)).unwrap_or(MedClass::Other)
}
fn med(p: &MedPick) -> Body {
    Body::Med { class: p.class, name: p.name.into(), dose: Some(p.dose.into()), unit: Some(p.unit.into()), route: Some(p.route.into()) }
}

#[component]
fn Menu() -> impl IntoView {
    let a = app();
    let go = move |s: Sheet| move |_| a.sheet.set(Some(s.clone()));
    let has = a.cur.get_untracked().is_some();
    view! {
        <div class="list">
            {has.then(|| view! {
                <button on:click=go(Sheet::Handoff)>{icon("send")}<span>"Hand off this casualty"<small>"To another phone, MIST, PDF, paper"</small></span></button>
                <button on:click=go(Sheet::Timeline)>{icon("clock")}<span>"Timeline"<small>"Every entry, with who and when"</small></span></button>
                <button on:click=move |_| { let closed = a.card.with_untracked(|c| c.closed); a.record(if closed { Body::Reopened } else { Body::Closed }); a.sheet.set(None) }>{icon("done")}<span>{if a.card.with_untracked(|c| c.closed) { "Reopen this card" } else { "Close this card" }}<small>"A closed card can be removed from the phone after it syncs"</small></span></button>
            })}
            <button on:click=go(Sheet::Find(String::new()))>{icon("search")}<span>"Find a record"<small>"By name, ID, injury or treatment"</small></span></button>
            <button on:click=go(Sheet::Receive)>{icon("receive")}<span>"Receive a casualty"<small>"Scan, tap or pick a phone nearby"</small></span></button>
            {move || { let closed: Vec<_> = a.recs.with(|r| r.iter().filter_map(|r| { let c = Card::build(&r.events); c.closed.then(|| (r.id.clone(), r.number, c.identity.display())) }).collect()); (!closed.is_empty()).then(|| view! {
                <h3>"Closed cards"</h3>{closed.into_iter().map(|(id, n, name)| view! { <button on:click=move |_| { a.cur.set(Some(id.clone())); a.sheet.set(None) }>{format!("C{n} {}", name.unwrap_or_else(|| "Unidentified".into()))}</button> }).collect_view()}
            }) }}
            <button on:click=go(Sheet::Roster)>{icon("people")}<span>"Unit roster"<small>{move || { let n: usize = a.rosters.with(|r| r.iter().map(|r| r.people.len()).sum()); if n == 0 { "None loaded".to_string() } else { format!("{n} people loaded") } }}</small></span></button>
            <button on:click=go(Sheet::Settings)>{icon("settings")}<span>"Settings"<small>"Sync, storage, display, security, emergency wipe"</small></span></button>
            <button on:click=move |_| a.lock()>{icon("lock")}<span>"Lock"</span></button>
        </div>
    }
}

#[component]
pub fn NoteBox() -> impl IntoView {
    let a = app();
    view! { <button class="wide plain" on:click=move |_| a.pick.set(Some(pick::notes(Callback::new(move |v: Vec<String>| for n in v { a.record(Body::Note { text: n }); }))))>"Add a note"</button> }
}

#[component]
fn SidePick(proc: Proc) -> impl IntoView {
    let a = app();
    let site = RwSignal::new(None::<&'static str>);
    let pick = move |s: Side| {
        let region = match (proc, s) {
            (Proc::EyeShield, Side::R) => Region::REye,
            (Proc::EyeShield, Side::L) => Region::LEye,
            (_, Side::R) => Region::RChest,
            (_, Side::L) => Region::LChest,
        };
        a.record(Body::Proc { proc, region: Some(region), side: Some(s), kind: None, site: site.get_untracked().map(str::to_string), worked: None });
        a.sheet.set(None);
    };
    view! {
        {(proc == Proc::NeedleD).then(|| view! { <div class="grid2">{["5th ICS AAL", "2nd ICS MCL"].map(|s| mark(s, move || if site.get() == Some(s) { "on" } else { "" }, move || site.set(Some(s))))}</div> })}
        <div class="grid2 tall"><button class="act" on:click=move |_| pick(Side::R)>"Right"</button><button class="act" on:click=move |_| pick(Side::L)>"Left"</button></div>
    }
}

/// Change the time, correct or remove one entry.
#[component]
fn Entry(id: String) -> impl IntoView {
    let a = app();
    let id = RwSignal::new(id);
    let typed = RwSignal::new(String::new());
    let swap = move |at: Option<Ms>, body: Option<Body>| {
        if let Some(n) = a.replace(&id.get_untracked(), at, body) {
            id.set(n);
            native::buzz(15);
        }
    };
    let tq_again = move |action: TqAction, limb, kind: Option<String>| { a.record(Body::Tq { limb, action, kind }); a.sheet.set(None) };
    move || {
        let Some(e) = a.find(&id.get()) else { return view! { <p>"This entry was removed."</p> }.into_any() };
        let at = e.at;
        let how = match e.method { Method::Tap => "tapped", Method::Voice => "dictated", Method::Photo => "from a photo", Method::Ai => "read by the AI, agreed by a person", Method::Scan => "scanned", Method::Roster => "from the roster", Method::Handoff => "handed off", Method::Sync => "from the server" };
        let extra = match e.body.clone() {
            Body::Tq { limb, kind, .. } => {
                let k = kind.clone();
                view! {
                    <h3>"This tourniquet"</h3>
                    <div class="grid2">{[TqAction::Reassessed, TqAction::Reapplied, TqAction::Converted, TqAction::Removed].map(|x| { let k = k.clone(); view! { <button class="act" on:click=move |_| tq_again(x, limb, k.clone())>{format!("{} now", x.label())}</button> } })}</div>
                    <h3>"Type"</h3>
                    <div class="grid3">{TQ_TYPES.iter().map(|t| { let on = kind.as_deref() == Some(*t); let b = e.body.clone(); mark(*t, move || if on { "on" } else { "" }, move || { let mut b = b.clone(); if let Body::Tq { kind, .. } = &mut b { *kind = Some((*t).into()) } swap(None, Some(b)) }) }).collect_view()}</div>
                }.into_any()
            }
            Body::Proc { proc, kind, worked, .. } => {
                let kinds: &'static [&'static str] = match proc { Proc::DressingHemostatic | Proc::WoundPacking => HEMOSTATIC, Proc::Hypothermia => &["HPMK", "Blizzard", "Active warming", "Blanket"], Proc::ChestSeal => &["Vented", "Non-vented"], Proc::TqJunctional => &["SJT", "CRoC", "JETT"], Proc::IoAccess => &["Sternum", "Humerus", "Tibia"], _ => &[] };
                let (b1, b2) = (e.body.clone(), e.body.clone());
                view! {
                    {(!kinds.is_empty()).then(|| view! { <h3>"Type"</h3><div class="grid3">{kinds.iter().map(|t| { let on = kind.as_deref() == Some(*t); let b = b1.clone(); mark(*t, move || if on { "on" } else { "" }, move || { let mut b = b.clone(); if let Body::Proc { kind, .. } = &mut b { *kind = Some((*t).into()) } swap(None, Some(b)) }) }).collect_view()}</div> })}
                    {matches!(proc, Proc::NeedleD | Proc::ChestTube | Proc::FingerThoracostomy).then(|| view! { <h3>"Did it help?"</h3><div class="grid2">{[(true, "Improved"), (false, "No change")].map(|(w, t)| { let b = b2.clone(); mark(t, move || if worked == Some(w) { "on" } else { "" }, move || { let mut b = b.clone(); if let Body::Proc { worked, .. } = &mut b { *worked = Some(w) } swap(None, Some(b)) }) })}</div> })}
                    {kinds.is_empty().then(|| ())}
                    <button class="wide plain" on:click={ let b = e.body.clone(); move |_| { a.record(b.clone()); a.sheet.set(None) } }>"Record another one now"</button>
                }.into_any()
            }
            _ => ().into_any(),
        };
        let gone = e.id.clone();
        let target = e.id.clone();
        let waiting = !e.confirmed && a.recs.with(|r| !r.iter().flat_map(|r| &r.events).any(|x| matches!(&x.body, Body::Confirm { target: t } if *t == e.id)));
        view! {
            <p class="entry-what">{handoff::describe(&e.body)}</p>
            <p class="entry-who">{format!("{} {}, {how}", e.author.role, e.author.name)}</p>
            {waiting.then(|| view! { <button class="confirm" on:click=move |_| { if let Some(e) = a.find(&target) { crate::advise::confirm(a, vec![e]); } a.sheet.set(None) }>"Confirm"</button> })}
            <div class="entry-time"><b>{a.time(at)}</b>
                <div>{[(-10, "-10"), (-5, "-5"), (-1, "-1"), (1, "+1")].map(|(m, t)| view! { <button on:click=move |_| swap(Some(at + m * 60_000), None)>{t}</button> })}</div>
            </div>
            <form class="typed" on:submit=move |ev| { ev.prevent_default(); let d: String = typed.get_untracked().chars().filter(char::is_ascii_digit).collect(); if let Some(h) = d.parse::<u16>().ok().filter(|h| d.len() == 4 && h / 100 < 24 && h % 100 < 60) { swap(Some(resolve_hhmm(h, now_ms(), a.offset().unwrap_or(0))), None); typed.set(String::new()); } else { native::buzz(60); a.error.set(Some("Enter the time as four digits, such as 1432.".into())) } }>
                <div class="voiced grow"><input type="text" inputmode="numeric" maxlength="5" placeholder="Set time, such as 1432" aria-label="Set time" prop:value=move || typed.get() on:input=move |ev| typed.set(event_target_value(&ev))/><Dictate kind=Say::Digits put=Callback::new(move |v| typed.set(v))/></div><button type="submit">"Set"</button>
            </form>
            {extra}
            <button class="wide remove" on:click=move |_| { a.void(vec![gone.clone()]); a.sheet.set(None) }>"Remove this entry"</button>
        }.into_any()
    }
}

/// Large keypad that moves to the next value by itself.
#[component]
fn VitalsPad() -> impl IntoView {
    let a = app();
    const F: [(&str, u16); 5] = [("Pulse", 260), ("Systolic", 280), ("Diastolic", 180), ("Resp", 80), ("SpO2 %", 100)];
    let vals = RwSignal::new([const { String::new() }; 5]);
    let at = RwSignal::new(0usize);
    let avpu = RwSignal::new(None::<Avpu>);
    let pain = RwSignal::new(None::<u8>);
    let site = RwSignal::new(None::<&'static str>);
    let key = move |d: char| {
        native::buzz(10);
        let i = at.get_untracked();
        let mut full = false;
        vals.update(|v| {
            let mut s = v[i].clone();
            s.push(d);
            if s.parse::<u16>().is_ok_and(|n| n <= F[i].1) && s.len() <= 3 {
                v[i] = s;
            }
            // Done when no further digit could make a believable value.
            full = v[i].len() == 3 || (v[i].len() == 2 && v[i].parse::<u16>().is_ok_and(|n| n * 10 > F[i].1));
        });
        if full && i < 4 {
            at.set(i + 1);
        }
    };
    let save = move |_| {
        let n = |i: usize| vals.with_untracked(|v| v[i].parse::<u16>().ok());
        let v = Vitals { pulse: n(0), pulse_site: site.get_untracked().map(str::to_string), sys: n(1), dia: n(2), resp: n(3), spo2: n(4), avpu: avpu.get_untracked(), pain: pain.get_untracked(), etco2: None };
        if !v.is_empty() {
            a.record(Body::Vitals { v });
        }
        a.sheet.set(None);
    };
    view! {
        <div class="vitals-pad">
            <div class="cells">{(0..5).map(|i| view! { <button class="vcell" class:on=move || at.get() == i on:click=move |_| at.set(i)><small>{F[i].0}</small><b>{move || vals.with(|v| if v[i].is_empty() { "--".into() } else { v[i].clone() })}</b></button> }).collect_view()}</div>
            <div class="avpu">{Avpu::ALL.map(|v| view! { <button class:on=move || avpu.get() == Some(v) on:click=move |_| { native::buzz(10); avpu.set(if avpu.get_untracked() == Some(v) { None } else { Some(v) }) }><b>{v.letter()}</b><small>{v.word()}</small></button> })}</div>
            <div class="keys">
                {['1', '2', '3', '4', '5', '6', '7', '8', '9'].map(|d| view! { <button on:click=move |_| key(d)>{d.to_string()}</button> })}
                <button class="fn" disabled=move || vals.with(|v| v[at.get()].is_empty()) on:click=move |_| { vals.update(|v| { v[at.get_untracked()].pop(); }) }>"Delete"</button>
                <button on:click=move |_| key('0')>"0"</button>
                <button class="fn" on:click=move |_| at.update(|i| *i = (*i + 1) % 5)>"Next"</button>
            </div>
            <p class="lbl">"Pain"</p>
            <div class="pain">{(0..=10u8).map(|p| view! { <button class:on=move || pain.get() == Some(p) on:click=move |_| pain.set(if pain.get_untracked() == Some(p) { None } else { Some(p) })>{p}</button> }).collect_view()}</div>
            <div class="grid3">{["Radial", "Carotid", "Femoral"].map(|s| mark(format!("{s} pulse"), move || if site.get() == Some(s) { "on" } else { "" }, move || site.set(if site.get_untracked() == Some(s) { None } else { Some(s) })))}</div>
            <button class="confirm stick" on:click=save>"Save vitals"</button>
        </div>
    }
}

#[component]
pub fn Meds(class: Option<MedClass>) -> impl IntoView {
    let a = app();
    let advanced = a.profile.with_untracked(|p| is_advanced(&p.role));
    let custom = RwSignal::new(None::<(String, MedClass)>);
    let dose = RwSignal::new(String::new());
    let unit = RwSignal::new("mg");
    let done = move |b: Body| { a.record(b); a.sheet.set(None) };
    let mut groups: Vec<(&'static str, Vec<&'static MedPick>)> = Vec::new();
    for p in MEDS.iter().filter(|p| class.is_none_or(|c| c == p.class) && (advanced || !p.advanced)) {
        match groups.iter_mut().find(|g| g.0 == p.name) {
            Some(g) => g.1.push(p),
            None => groups.push((p.name, vec![p])),
        }
    }
    let no_drug = RwSignal::new(false);
    view! {
        {(class != Some(MedClass::Antibiotic) && class != Some(MedClass::Other)).then(|| view! { <button class="wide" on:click=move |_| { a.record_all(pill_pack(), Method::Tap, true); a.sheet.set(None) }>"Combat pill pack taken"<small>"Acetaminophen 1300 mg, meloxicam 15 mg, suzetrigine 100 mg"</small></button> })}
        {groups.into_iter().map(|(name, picks)| view! {
            <h3>{name}</h3>
            <div class="grid2">{picks.into_iter().map(|p| view! { <button class=format!("dose r-{}", p.route.to_lowercase()) on:click=move |_| done(med(p))><b>{format!("{} {}", p.dose, p.unit)}</b><span>{p.route}</span></button> }).collect_view()}</div>
        }).collect_view()}
        <h3>"Another drug or dose"</h3>
        <PickField label="Drug" show=Signal::derive(move || custom.get().map(|c| c.0).unwrap_or_default()) hint="Search or add" bad=Signal::derive(move || no_drug.get() && custom.with(Option::is_none)) open=Callback::new(move |_| a.pick.set(Some(pick::drugs(class, Callback::new(move |v: Vec<String>| for n in v { let c = class.unwrap_or_else(|| class_of(&n)); custom.set(Some((n, c))) })))))/>
        <div class="dose-row">
            <div class="voiced dose-in"><label class="field"><span>"Dose"</span><input type="text" inputmode="decimal" prop:value=move || dose.get() on:input=move |e| dose.set(event_target_value(&e))/></label><Dictate kind=Say::Amount put=Callback::new(move |v| dose.set(v))/></div>
            {["mg", "mcg", "g", "ml"].map(|u| mark(u, move || if unit.get() == u { "on" } else { "" }, move || unit.set(u)))}
        </div>
        <p class="lbl" class:need=move || no_drug.get() && custom.with(Option::is_none) role="status">{move || if no_drug.get() && custom.with(Option::is_none) { "Choose the drug first" } else { "Tap the route to save" }}</p>
        <div class="grid3">{ROUTES.iter().map(|r| view! { <button class="act" on:click=move |_| if let Some((name, class)) = custom.get_untracked().filter(|c| !c.0.trim().is_empty()) { let d = dose.get_untracked().trim().to_string(); done(Body::Med { class, name: name.trim().into(), unit: (!d.is_empty()).then(|| unit.get_untracked().into()), dose: (!d.is_empty()).then_some(d), route: Some((*r).into()) }) } else { native::buzz(60); no_drug.set(true) }>{*r}</button> }).collect_view()}</div>
    }
}

#[component]
fn Fluids(blood: bool) -> impl IntoView {
    let a = app();
    let route = RwSignal::new("IV");
    let list = if blood { BLOOD } else { FLUIDS };
    view! {
        <div class="grid2">{["IV", "IO"].map(|r| mark(r, move || if route.get() == r { "on" } else { "" }, move || route.set(r)))}</div>
        {list.iter().map(|(n, v)| view! {
            <h3>{*n}</h3>
            <div class="grid3">{[v / 2, *v, v * 2].map(|ml| view! { <button class="act" on:click=move |_| { a.record(Body::Fluid { blood, name: (*n).into(), volume_ml: Some(ml), route: Some(route.get_untracked().into()) }); a.sheet.set(None) }>{format!("{ml} ml")}</button> })}</div>
        }).collect_view()}
    }
}

#[component]
pub fn Timeline() -> impl IntoView {
    let a = app();
    view! { <div class="timeline">
        {move || {
            let cur = a.cur.get();
            a.recs.with(|r| r.iter().find(|r| Some(&r.id) == cur.as_ref()).map(|r| {
                let dead = card::voided(&r.events);
                let ok = card::confirmed_later(&r.events);
                let mut v: Vec<_> = r.events.iter().filter(|e| !matches!(e.body, Body::Void { .. } | Body::Confirm { .. } | Body::Walk { .. } | Body::Chat { .. })).map(|e| (e.clone(), dead.contains(e.id.as_str()), e.confirmed || ok.contains(e.id.as_str()))).collect();
                v.sort_by_key(|(e, _, _)| std::cmp::Reverse((e.at, e.recorded)));
                v
            })).unwrap_or_default().into_iter().map(|(e, gone, ok)| {
                let id = e.id.clone();
                view! { <button class="tr" class:gone=gone class:unsure=!ok && !gone disabled=gone on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))><i>{a.time(e.at)}</i><span>{handoff::describe(&e.body)}<small>{if e.author.name.is_empty() { e.author.role.clone() } else { e.author.name.clone() }}</small></span></button> }
            }).collect_view()
        }}
    </div> }
}
