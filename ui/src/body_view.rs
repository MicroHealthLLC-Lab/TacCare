//! Body mode (where, then what) and the under-fire screen.
use crate::{app::*, card_view::proc_btn, figure::Figure, icon, native};
use leptos::prelude::*;
use taccare_core::body::{Limb, Region, View};
use taccare_core::timers::hm;
use taccare_core::*;

#[component]
pub fn BodyView() -> impl IntoView {
    let a = app();
    let view_ = RwSignal::new(View::Front);
    view! {
        <div class="body-mode">
            <div class="body-stage">
                {move || { let v = view_.get(); view! { <Figure view=v on_pick=Callback::new(move |r| a.sheet.set(Some(Sheet::Region(r, v))))/> } }}
                <p class="side-note">{move || if view_.get() == View::Front { "Front. Casualty's right is on your left." } else { "Back. Casualty's left is on your left." }}</p>
                <button class="flip in-body" on:click=move |_| view_.update(|v| *v = if *v == View::Front { View::Back } else { View::Front })>{icon("flip")}{move || if view_.get() == View::Front { "Back" } else { "Front" }}</button>
            </div>
            <Rail/>
        </div>
    }
}

#[component]
fn Rail() -> impl IntoView {
    let a = app();
    let held = StoredValue::new(0i64);
    view! {
        <div class="rail" role="group" aria-label="MARCH PAWS">
            {Step::ALL.map(|s| view! {
                <button class=move || ["", "clear", "done"][a.card.with(|c| c.step_state(s)) as usize] aria-label=s.label()
                    on:pointerdown=move |_| held.set_value(now_ms())
                    on:contextmenu=move |e| e.prevent_default()
                    on:click=move |_| { if now_ms() - held.get_value() > 550 { a.record(Body::StepClear { step: s }) } else { a.sheet.set(Some(Sheet::Step(s))) } }>
                    <b>{s.letter()}</b><small>{match s { Step::M => "Bleed", Step::A => "Airway", Step::R => "Resp", Step::C => "Circ", Step::H => "Warm", Step::P => "Pain", Step::Abx => "Abx", Step::W => "Wound", Step::S => "Splint" }}</small>
                </button>
            })}
        </div>
    }
}

/// Actions for one MARCH-PAWS step.
#[component]
pub fn StepSheet(step: Step) -> impl IntoView {
    let a = app();
    let close = move || a.sheet.set(None);
    let procs: &[Proc] = match step {
        Step::M => &[Proc::TqJunctional, Proc::TqTruncal, Proc::WoundPacking, Proc::DressingHemostatic, Proc::DressingPressure],
        Step::A => &[Proc::AirwayIntact, Proc::AirwayPosition, Proc::Suction, Proc::Npa, Proc::Sga, Proc::Cric, Proc::EtTube],
        Step::R => &[Proc::ChestSeal, Proc::NeedleD, Proc::O2, Proc::Bvm, Proc::ChestTube, Proc::FingerThoracostomy],
        Step::C => &[Proc::IvAccess, Proc::IoAccess, Proc::PelvicBinder],
        Step::H => &[Proc::Hypothermia],
        Step::P => &[Proc::Disarmed],
        Step::Abx => &[],
        Step::W => &[Proc::DressingOther, Proc::EyeShield, Proc::EviscerationCover],
        Step::S => &[Proc::Splint],
    };
    view! {
        {(step == Step::M).then(|| view! { <div class="quad">{Limb::ALL.map(crate::card_view::tq_slab)}</div> })}
        <div class="grid2">{procs.iter().map(|p| proc_btn(*p)).collect_view()}</div>
        {(step == Step::C).then(|| view! {
            <div class="grid2">
                <button class="act" on:click=move |_| a.sheet.set(Some(Sheet::Meds(Some(MedClass::Other))))>"TXA, calcium"</button>
                <button class="act" on:click=move |_| a.sheet.set(Some(Sheet::Fluids(true)))>"Blood"</button>
                <button class="act" on:click=move |_| a.sheet.set(Some(Sheet::Fluids(false)))>"Fluid"</button>
                <button class="act" on:click=move |_| a.sheet.set(Some(Sheet::Vitals))>"Pulse and BP"</button>
            </div>
        })}
        {(step == Step::H).then(|| crate::mark("Suspected moderate or severe TBI", move || if a.card.with(|c| c.tbi) { "on" } else { "" }, move || a.record(Body::Tbi { on: !a.card.with_untracked(|c| c.tbi) })))}
        {(step == Step::P).then(|| view! { <crate::sheets::Meds class=Some(MedClass::Analgesic)/> })}
        {(step == Step::Abx).then(|| view! { <crate::sheets::Meds class=Some(MedClass::Antibiotic)/> })}
        <button class="wide" on:click=move |_| { a.record(Body::StepClear { step }); close() }>"Checked, nothing needed"</button>
    }
}

/// What can be done at the place that was tapped.
#[component]
pub fn RegionSheet(region: Region, view: View) -> impl IntoView {
    let a = app();
    let done = move |b: Body| { a.record(b); a.sheet.set(None) };
    let wound = move |kind: &'static str, m: Option<Mechanism>| Body::Wound { region, view, mechanism: m, kind: Some(kind.into()) };
    let treat = move |p: Proc| Body::Proc { proc: p, region: Some(region), side: region.side(), kind: (p == Proc::WoundPacking).then(|| "Combat Gauze".into()), site: None, worked: None };
    let mut acts: Vec<(&'static str, bool, Body)> = Vec::new();
    if let Some(l) = region.limb() {
        acts.push(("Tourniquet", true, Body::Tq { limb: l, action: TqAction::Applied, kind: Some(a.prefs.with_untracked(|p| p.tq_type.clone())) }));
    }
    if region.is_eye() {
        acts.push(("Eye shield", false, treat(Proc::EyeShield)));
    } else if region.is_chest() {
        acts.push(("Chest seal", false, treat(Proc::ChestSeal)));
        if region.side().is_some() {
            acts.push(("Needle-D", false, treat(Proc::NeedleD)));
        }
    } else if matches!(region, Region::Pelvis | Region::Groin | Region::Buttocks) {
        acts.push(("Junctional TQ", false, treat(Proc::TqJunctional)));
        acts.push(("Pelvic binder", false, treat(Proc::PelvicBinder)));
    } else if region == Region::Abdomen {
        acts.push(("Evisceration cover", false, treat(Proc::EviscerationCover)));
    }
    if !region.is_eye() {
        if !region.is_chest() && region != Region::Face {
            acts.push(("Packed with gauze", false, treat(Proc::WoundPacking)));
        }
        acts.push(("Pressure dressing", false, treat(Proc::DressingPressure)));
    }
    if region.limb().is_some() {
        acts.push(("Splint", false, treat(Proc::Splint)));
    }
    // The mechanisms already marked come first: that is the link the paper form asks for.
    let mut wounds: Vec<(&'static str, Option<Mechanism>)> = a.card.with_untracked(|c| c.mechanisms.iter().filter(|m| !matches!(m, Mechanism::Burn)).map(|m| (m.label(), Some(*m))).collect());
    for w in [("GSW", Some(Mechanism::Gsw)), ("Fragment wound", None), ("Laceration", None), ("Amputation", None), ("Fracture", None), ("Bruise or crush", None)] {
        if !wounds.iter().any(|x| x.0 == w.0) && !(w.0 == "Amputation" && region.limb().is_none()) {
            wounds.push(w);
        }
    }
    let burnt = a.card.with_untracked(|c| c.burns.iter().find(|b| b.1 == region && b.2 == view).map(|b| b.0.clone()));
    let here = move || a.card.with(|c| {
        let mut v: Vec<(String, String)> = c.wounds.iter().filter(|w| w.region == region && w.view == view).map(|w| (w.event.clone(), w.kind.clone().unwrap_or_default())).collect();
        v.extend(c.procs.iter().filter(|p| p.region == Some(region)).map(|p| (p.event.clone(), p.proc.label().into())));
        v
    });
    view! {
        <h3>"Injury here"</h3>
        <div class="grid2">
            {wounds.into_iter().map(|(t, m)| { let kind = m.map_or(t, |m| m.wound_word()); view! { <button class="act" on:click=move |_| {
                let mut items = vec![(None, wound(kind, m))];
                if let Some(m) = m { if !a.card.with_untracked(|c| c.mechanisms.contains(&m)) { items.push((None, Body::Mechanism { value: m, on: true, text: None })); } }
                a.record_all(items, Method::Tap, true); a.sheet.set(None)
            }>{t}</button> } }).collect_view()}
            <button class="act" on:click=move |_| match &burnt {
                Some(id) => { a.void(vec![id.clone()]); a.sheet.set(None) }
                None => {
                    let mut items = vec![(None, Body::Burn { region, view })];
                    if !a.card.with_untracked(|c| c.mechanisms.contains(&Mechanism::Burn)) { items.push((None, Body::Mechanism { value: Mechanism::Burn, on: true, text: None })); }
                    a.record_all(items, Method::Tap, true); a.sheet.set(None)
                }
            }>{if a.card.with_untracked(|c| c.burns.iter().any(|b| b.1 == region && b.2 == view)) { "Remove burn" } else { "Burn" }}</button>
        </div>
        <h3>"Treatment here"</h3>
        <div class="grid2">{acts.into_iter().map(|(t, hot, b)| view! { <button class="act" class:hot=hot on:click=move |_| done(b.clone())>{t}</button> }).collect_view()}</div>
        {move || { let h = here(); (!h.is_empty()).then(|| view! { <h3>"Already recorded here"</h3><div class="table">{h.into_iter().map(|(id, t)| view! { <button class="tr" on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))><span>{t}</span></button> }).collect_view()}</div> }) }}
    }
}

/// One hand, no reading, no navigation. Works while locked.
#[component]
pub fn Fire() -> impl IntoView {
    let a = app();
    let locked = move || a.gate.get() == Gate::Locked;
    let quad = move |l: Limb| {
        view! {
            <button class="q" class:on=move || a.card.with(|c| c.tqs.get(&l).is_some_and(|t| t.on()))
                on:click=move |_| { native::buzz(80); let k = a.prefs.with_untracked(|p| p.tq_type.clone()); a.record(Body::Tq { limb: l, action: TqAction::Applied, kind: Some(k) }) }>
                <span>{match l { Limb::RArm => "Right arm", Limb::LArm => "Left arm", Limb::RLeg => "Right leg", Limb::LLeg => "Left leg" }}</span>
                <b>{move || a.card.with(|c| c.tqs.get(&l).filter(|t| t.on()).map(|t| t.applied)).map_or("TQ".to_string(), |t| hm(a.now.get() - t))}</b>
                <small>{move || a.card.with(|c| c.tqs.get(&l).filter(|t| t.on()).map(|t| t.applied)).map_or("tap when on".to_string(), |t| format!("on at {}", a.time(t)))}</small>
            </button>
        }
    };
    let leave = move |_| {
        a.toast.set(None);
        a.fire.set(false);
        if a.gate.get_untracked() == Gate::Locked {
            // Forget what was just recorded, so the locked phone cannot show it.
            a.send("capture_done", serde_json::json!({}));
            a.recs.set(Vec::new());
            a.cur.set(None);
        }
    };
    view! {
        <div class="fire">
            <div class="fire-top">
                <button on:click=leave>{move || if locked() { "Done" } else { "Card" }}</button>
                <b>{move || a.cur.get().map_or("New casualty".into(), |_| a.card.with(|c| c.label()))}</b>
                {move || a.toast.get().filter(|t| !t.ids.is_empty()).map(|t| { let ids = t.ids.clone(); view! { <button on:click=move |_| a.void(ids.clone())>"Undo"</button> } })}
            </div>
            <div class="quads">
                {move || if a.prefs.with(|p| p.from_head) { [Limb::LLeg, Limb::RLeg, Limb::LArm, Limb::RArm] } else { Limb::ALL }.map(quad)}
            </div>
            <div class="fire-bottom">
                <button class="next" on:click=move |_| a.next_casualty()>"Next casualty"</button>
                <button class="round" aria-label="Camera" on:click=move |_| a.sheet.set(Some(Sheet::Camera))>{icon("camera")}</button>
                <crate::talk::MicButton/>
            </div>
        </div>
    }
}
