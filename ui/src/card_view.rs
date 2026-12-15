//! The DD Form 1380, live. Same order and wording as the JUL 2025 form.
use crate::{app::*, figure::Figure, icon, mark};
use leptos::prelude::*;
use taccare_core::body::{Limb, Region, Side, View};
use taccare_core::timers::{form_date, hm, spo2_low};
use taccare_core::*;

#[component]
pub fn CardView() -> impl IntoView {
    let a = app();
    let side = a.side;
    let start = StoredValue::new((0, 0));
    let tab = move |n: u8, label: &'static str| view! {
        <button class:on=move || side.get() == n aria-pressed=move || (side.get() == n).to_string() on:click=move |_| side.set(n)>{label}
            {move || (n == 2).then(|| a.card.with(|c| c.notes.len())).filter(|k| *k > 0).map(|k| view! { <b class="count">{k}</b> })}</button>
    };
    view! {
        <div class="sides" role="group" aria-label="Side of the card">{tab(0, "Front")}{tab(1, "Treatments")}{tab(2, "Notes")}</div>
        <div class="card-pages" class:flipped=move || side.get() == 1 class:noted=move || side.get() == 2
            on:pointerdown=move |e| start.set_value((e.client_x(), e.client_y()))
            on:pointerup=move |e| {
                let (x, y) = start.get_value();
                let (dx, dy) = (e.client_x() - x, e.client_y() - y);
                if dx.abs() > 90 && dx.abs() > dy.abs() * 2 { side.update(|s| *s = if dx < 0 { (*s + 1).min(2) } else { s.saturating_sub(1) }); }
            }>
            <section class="card front" aria-label="Card, front"><Front/></section>
            <section class="card back" aria-label="Card, back"><Back/></section>
            <section class="card notes-page" aria-label="Notes"><h2>"Notes"</h2><p class="hint">"Anything you say that has no box on the card is kept here, word for word."</p><Notes/></section>
        </div>
    }
}

/// Free notes. On the form they are at the foot of the back; they also have a tab of their own.
#[component]
fn Notes() -> impl IntoView {
    let a = app();
    view! {
        <crate::sheets::NoteBox/>
        <div class="notes">
            {move || a.card.with(|c| c.notes.clone()).into_iter().rev().map(|(id, at, t, ok)| view! { <button class="tr" class:unsure=!ok on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))><span>{t}</span><i>{a.time(at)}</i></button> }).collect_view()}
            {move || a.card.with(|c| c.off_form_notes(|t| a.time(t))).into_iter().map(|t| view! { <p>{t}</p> }).collect_view()}
        </div>
    }
}

pub fn tq_slab(limb: Limb) -> impl IntoView {
    let a = app();
    let slow = Memo::new(move |_| a.now.get() / 5000 * 5000);
    move || {
        let t = a.card.with(|c| c.tqs.get(&limb).cloned());
        match t {
            Some(t) if t.on() => {
                let id = t.event.clone();
                view! {
                    <button class="slab on" class:unsure=!t.confirmed aria-label=format!("Tourniquet {} on at {}", limb.words(), a.time(t.applied)) on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))>
                        <span>{limb.label()}</span><b>{hm(slow.get() - t.applied)}</b><small>{a.time(t.applied)}</small>
                    </button>
                }.into_any()
            }
            other => view! {
                <button class="slab" aria-label=format!("Tourniquet {} now", limb.words()) on:click=move |_| { let k = a.prefs.with_untracked(|p| p.tq_type.clone()); a.record(Body::Tq { limb, action: TqAction::Applied, kind: Some(k) }) }>
                    <span>{limb.label()}</span><b>"TQ"</b><small>{other.map(|t| t.last.label().to_string()).unwrap_or_else(|| "tap when on".into())}</small>
                </button>
            }.into_any(),
        }
    }
}

#[component]
fn Front() -> impl IntoView {
    let a = app();
    let pick = move |view: View| Callback::new(move |r: Region| a.sheet.set(Some(Sheet::Region(r, view))));
    let mech = move |m: Mechanism| {
        mark(m.label(), move || if a.card.with(|c| c.mechanisms.contains(&m)) { "on" } else { "" }, move || {
            let on = !a.card.with_untracked(|c| c.mechanisms.contains(&m));
            if m == Mechanism::Other && on {
                a.pick.set(Some(crate::pick::mechanisms(Callback::new(move |v: Vec<String>| for t in v { a.record(Body::Mechanism { value: Mechanism::Other, on: true, text: Some(t) }); }))));
            } else {
                a.record(Body::Mechanism { value: m, on, text: None });
            }
        })
    };
    let or = |v: Option<String>| v.unwrap_or_default();
    view! {
        <h2 class="form-title">"Tactical Combat Casualty Care (TCCC) card"</h2>
        <div class="line evac-line">
            <span class="tag">"Evac"</span>
            {[Evac::Urgent, Evac::Priority, Evac::Routine].map(|e| mark(e.label(), move || if a.card.with(|c| c.evac.map(Evac::card_box) == Some(e.card_box())) { "on" } else { "" }, move || a.record(Body::Evac { value: e })))}
        </div>
        <button class="identity" on:click=move |_| a.sheet.set(Some(Sheet::Identity))>
            {move || a.card.with(|c| {
                let i = &c.identity;
                let cells = [
                    ("Name (Last, First)", or(i.display()), "w3"), ("Last 4", or(i.last4.clone()), ""),
                    ("Sex", or(i.sex.clone()), ""), ("Service", or(i.service.clone()), ""), ("Unit", or(i.unit.clone()), "w2"),
                    ("Date", form_date(c.injury_time.unwrap_or(c.created), a.offset()), "w2 num"), ("Time of injury", or(c.injury_time.map(|t| a.time(t))), "w2 num"),
                    ("Battle roster #", or(i.battle_roster()), "w2"), ("Allergies", or(i.allergies.clone()), "w2"),
                ];
                cells.map(|(k, v, w)| view! { <span class=format!("cell {w}")><small>{k}</small><b>{v}</b></span> })
            })}
        </button>
        <div class="line">
            <button class="mini" on:click=move |_| a.record(Body::InjuryTime)>{move || if a.card.with(|c| c.injury_time.is_some()) { "Injury time: set to now" } else { "Injured just now" }}</button>
        </div>
        <h3>"Mechanism of injury"<small>"mark all that apply"</small></h3>
        <div class="grid3">{Mechanism::ALL.map(mech)}</div>
        <h3>"Injury"<small>"tap the body"</small></h3>
        <div class="injury">
            <div class="tqs">{tq_slab(Limb::RArm)}{tq_slab(Limb::RLeg)}</div>
            <div class="figures">
                <figure><Figure view=View::Front on_pick=pick(View::Front)/><figcaption>"Front"</figcaption></figure>
                <figure><Figure view=View::Back on_pick=pick(View::Back)/><figcaption>"Back"</figcaption></figure>
            </div>
            <div class="tqs">{tq_slab(Limb::LArm)}{tq_slab(Limb::LLeg)}</div>
        </div>
        {move || a.card.with(|c| (!c.burns.is_empty()).then(|| format!("Burns: {}% of body", c.burn().1))).map(|t| view! { <p class="burnline">{t}</p> })}
        <h3>"Signs and symptoms"</h3>
        <VitalsTable/>
    }
}

#[component]
fn VitalsTable() -> impl IntoView {
    let a = app();
    view! {
        <div class="vitals">
            <table>
                {move || {
                    let c = a.card.get();
                    let v: Vec<_> = c.vitals.iter().rev().take(4).rev().cloned().collect();
                    let t = |x: Option<u16>| x.map(|x| x.to_string()).unwrap_or_default();
                    let tbi = c.tbi;
                    let row = |name: &'static str, f: &dyn Fn(&Vitals) -> (String, bool)| {
                        let cells: Vec<_> = v.iter().map(|(id, _, v, ok)| { let (s, low) = f(v); (id.clone(), s, low, *ok) }).collect();
                        view! { <tr><th scope="row">{name}</th>{cells.into_iter().map(|(id, s, low, ok)| view! { <td class:low=low class:unsure=!ok on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))>{s}</td> }).collect_view()}</tr> }
                    };
                    view! {
                        <tr><th scope="row">"Time"</th>{v.iter().map(|x| view! { <th scope="col">{a.time(x.1)}</th> }).collect_view()}</tr>
                        {row("Pulse", &|v| (format!("{}{}", t(v.pulse), v.pulse_site.as_ref().map(|s| format!(" {}", &s[..1].to_uppercase())).unwrap_or_default()), false))}
                        {row("Blood pressure", &|v| (v.sys.map(|s| format!("{s}/{}", v.dia.map_or("--".into(), |d| d.to_string()))).unwrap_or_default(), false))}
                        {row("Respiratory rate", &|v| (t(v.resp), false))}
                        {row("Pulse ox % O2 sat", &|v| (t(v.spo2), v.spo2.is_some_and(|s| spo2_low(s, tbi))))}
                        {row("AVPU", &|v| (v.avpu.map(|x| x.letter().to_string()).unwrap_or_default(), false))}
                        {row("Pain scale (0-10)", &|v| (v.pain.map(|x| x.to_string()).unwrap_or_default(), false))}
                    }
                }}
            </table>
            <button class="add-col" on:click=move |_| a.sheet.set(Some(Sheet::Vitals))>{icon("plus")}"Vitals"</button>
        </div>
    }
}

/// A treatment box. Tap marks it now; tap again opens it.
pub fn proc_btn(p: Proc) -> impl IntoView {
    proc_named(p, p.label())
}
pub fn proc_named(p: Proc, label: &'static str) -> impl IntoView {
    let a = app();
    mark(label, move || a.card.with(|c| c.procs.iter().rev().find(|m| m.proc == p).map_or("", |m| if m.confirmed { "on" } else { "on unsure" })), move || {
        if let Some(m) = a.card.with_untracked(|c| c.procs.iter().rev().find(|m| m.proc == p).map(|m| m.event.clone())) {
            a.sheet.set(Some(Sheet::Entry(m)));
        } else if matches!(p, Proc::NeedleD | Proc::ChestSeal | Proc::ChestTube | Proc::FingerThoracostomy | Proc::EyeShield) {
            a.sheet.set(Some(Sheet::Side(p)));
        } else {
            let kind = (p == Proc::DressingHemostatic).then(|| "Combat Gauze".to_string());
            a.record(Body::Proc { proc: p, region: None, side: None, kind, site: None, worked: None });
        }
    })
}

#[component]
fn Back() -> impl IntoView {
    let a = app();
    let eye = move |side: Side| {
        let region = if side == Side::R { Region::REye } else { Region::LEye };
        mark(if side == Side::R { "Eye shield R" } else { "Eye shield L" }, move || if a.card.with(|c| c.procs.iter().any(|m| m.proc == Proc::EyeShield && m.side == Some(side))) { "on" } else { "" }, move || {
            match a.card.with_untracked(|c| c.procs.iter().find(|m| m.proc == Proc::EyeShield && m.side == Some(side)).map(|m| m.event.clone())) {
                Some(id) => a.sheet.set(Some(Sheet::Entry(id))),
                None => a.record(Body::Proc { proc: Proc::EyeShield, region: Some(region), side: Some(side), kind: None, site: None, worked: None }),
            }
        })
    };
    let meds = move |class: MedClass, title: &'static str| {
        view! {
            <h4>{title}</h4>
            <div class="table">
                {move || a.card.with(|c| c.meds.iter().filter(|m| m.class == class).cloned().collect::<Vec<_>>()).into_iter().map(|m| { let id = m.event.clone(); view! {
                    <button class="tr" class:unsure=!m.confirmed on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))><span>{m.name.clone()}</span><b>{m.dose_text()}</b><i>{a.time(m.at)}</i></button>
                } }).collect_view()}
                <button class="tr add" aria-label=match class { MedClass::Analgesic => "Add analgesic", MedClass::Antibiotic => "Add antibiotic", MedClass::Other => "Add other medicine" } on:click=move |_| a.sheet.set(Some(Sheet::Meds(Some(class))))>{icon("plus")}"Add"</button>
            </div>
        }
    };
    let fluids = move |blood: bool, title: &'static str| {
        view! {
            <h4>{title}</h4>
            <div class="table">
                {move || a.card.with(|c| c.fluids.iter().filter(|m| m.blood == blood).cloned().collect::<Vec<_>>()).into_iter().map(|m| { let id = m.event.clone(); view! {
                    <button class="tr" class:unsure=!m.confirmed on:click=move |_| a.sheet.set(Some(Sheet::Entry(id.clone())))><span>{m.name.clone()}</span><b>{[m.volume_ml.map(|v| format!("{v} ml")), m.route.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ")}</b><i>{a.time(m.at)}</i></button>
                } }).collect_view()}
                <button class="tr add" aria-label=if blood { "Add blood product" } else { "Add fluid" } on:click=move |_| a.sheet.set(Some(Sheet::Fluids(blood)))>{icon("plus")}"Add"</button>
            </div>
        }
    };
    view! {
        <h2 class="form-title">"Treatments"</h2>
        <h3>"C: Tourniquet"<small>"limb tourniquets are on the front"</small></h3>
        <div class="grid3">
            {mark("Extremity", move || if a.card.with(|c| !c.tqs.is_empty()) { "on" } else { "" }, move || a.fire.set(true))}
            {proc_named(Proc::TqJunctional, "Junctional")}{proc_named(Proc::TqTruncal, "Truncal")}
        </div>
        <h3>"C: Dressing"</h3>
        <div class="grid3">{proc_named(Proc::DressingHemostatic, "Hemostatic")}{proc_named(Proc::DressingPressure, "Pressure")}{proc_named(Proc::DressingOther, "Other")}</div>
        <h3>"A: Airway"</h3>
        <div class="grid3">{proc_named(Proc::AirwayIntact, "Intact")}{proc_btn(Proc::Npa)}{proc_btn(Proc::Cric)}{proc_btn(Proc::EtTube)}{proc_btn(Proc::Sga)}</div>
        <h3>"B: Breathing"</h3>
        <div class="grid3">{proc_btn(Proc::O2)}{proc_btn(Proc::NeedleD)}{proc_btn(Proc::ChestTube)}{proc_btn(Proc::ChestSeal)}</div>
        <h3>"C: Fluids and blood"</h3>
        {fluids(false, "Fluid")}{fluids(true, "Blood product")}
        <h3>"Medications"</h3>
        {meds(MedClass::Analgesic, "Analgesic")}{meds(MedClass::Antibiotic, "Antibiotic")}{meds(MedClass::Other, "Other, such as TXA")}
        <h3>"Other"</h3>
        <div class="grid3">
            {mark("Combat pill pack", move || if a.card.with(|c| c.took_pill_pack()) { "on" } else { "" }, move || a.record_all(crate::sheets::pill_pack(), Method::Tap, true))}
            {eye(Side::R)}{eye(Side::L)}{proc_btn(Proc::Splint)}{proc_btn(Proc::Hypothermia)}
        </div>
        <h3>"Notes"</h3>
        <Notes/>
        <Photos/>
        <h3>"First responder"</h3>
        <p class="responder">{move || a.card.with(|c| c.first_responder.clone()).map(|f| if f.verified { format!("{} ({})", f.name, f.role) } else { "Recorded while locked, not verified".into() })}</p>
    }
}

#[component]
pub fn Photos() -> impl IntoView {
    let a = app();
    move || {
        let p = a.card.with(|c| c.photos.clone());
        (!p.is_empty()).then(|| view! {
            <h3>"Photos"</h3>
            <div class="photos">{p.into_iter().map(|(id, at)| { let open = id.clone(); view! {
                <button on:click=move |_| a.sheet.set(Some(Sheet::Photo(open.clone())))><crate::lens::Thumb id=id/><small>{a.time(at)}</small></button>
            } }).collect_view()}</div>
        })
    }
}
