//! Every record on this phone: by name, number, ID, unit, injury or treatment.
use crate::{app::*, icon, talk::Dictate};
use leptos::prelude::*;
use taccare_core::api::Rec;
use taccare_core::find;
use taccare_core::spoken::Say;
use taccare_core::*;

pub fn cards(a: App) -> Vec<(String, Card)> {
    let all = |r: &Vec<Rec>| r.iter().map(|r| { let mut c = Card::build(&r.events); c.number = r.number; (r.id.clone(), c) }).collect();
    a.recs.with(all)
}

/// One record in a list. `why` says what matched, when that is worth saying.
#[component]
pub fn RecordRow(id: String, c: Card, #[prop(optional_no_strip)] why: Option<String>, #[prop(optional_no_strip)] suggested: Option<Evac>) -> impl IntoView {
    let a = app();
    let i = &c.identity;
    let who = i.display().unwrap_or_else(|| "Unidentified".into());
    let hurt = handoff::mist(&c, None).into_iter().nth(1).map(|m| m.1).filter(|t| t != "Not recorded").unwrap_or_else(|| "No injury recorded".into());
    let ids = [i.last4.as_ref().map(|l| format!("last 4 {l}")), i.unit.clone()].into_iter().flatten().collect::<Vec<_>>().join(", ");
    let day = timers::form_date(c.last_activity, a.offset());
    let state = if let Some(e) = suggested { format!("{}, suggested", e.label()) } else if c.closed { "Closed".to_string() } else { c.evac.map_or("Open".into(), |e| e.label().to_string()) };
    view! {
        <button class=format!("record {}", crate::tint(c.number)) class:shut=c.closed on:click=move |_| { crate::native::cam_stop(); a.cur.set(Some(id.clone())); a.toast.set(None); a.sheet.set(None) }>
            <b>{c.label()}</b>
            <span><strong>{who}</strong>{why.map(|w| view! { <em>{w}</em> })}<small>{hurt}</small>{(!ids.is_empty()).then(|| view! { <small>{ids}</small> })}</span>
            <i>{state}<small>{format!("{day} {}", a.time(c.last_activity))}</small></i>
        </button>
    }
}

#[component]
pub fn FindSheet(query: String) -> impl IntoView {
    let a = app();
    let q = RwSignal::new(query);
    let all = Memo::new(move |_| cards(a));
    let urgent = RwSignal::new(false);
    view! {
        <div class="inline">
            <div class="voiced grow"><label class="field"><span>"Name, ID, number, injury or treatment"</span><input type="search" autocomplete="off" placeholder="Garcia, 1234, C2" prop:value=move || q.get() on:input=move |e| q.set(event_target_value(&e))/></label><Dictate kind=Say::Text put=Callback::new(move |v| q.set(v))/></div>
            <button class="act scan" on:click=move |_| a.sheet.set(Some(Sheet::Scan))>{icon("scan")}"Scan"</button>
        </div>
        {move || {
            let (v, text) = (all.get(), q.get());
            let only: Vec<Card> = v.iter().map(|x| x.1.clone()).collect();
            if v.is_empty() { return view! { <p class="hint">"No records on this phone yet."</p> }.into_any() }
            let blank = text.trim().is_empty();
            // Worst first, with the suggested category where none is set or the card points higher.
            let first = advice::order(&only);
            let worst = blank && urgent.get();
            let hits: Vec<(usize, Option<Evac>)> = if worst { first.iter().map(|(i, e, new)| (*i, e.filter(|_| *new))).collect() } else { find::find(&only, &text).into_iter().map(|i| (i, None)).collect() };
            view! {
                {(blank && first.len() > 1).then(|| view! { <div class="seg" role="group" aria-label="Order">
                    <button class:on=!worst aria-pressed=(!worst).to_string() on:click=move |_| urgent.set(false)>"Newest first"</button>
                    <button class:on=worst aria-pressed=worst.to_string() on:click=move |_| urgent.set(true)>"Who goes first"</button>
                </div> })}
                <p class="hint" role="status">{if worst { format!("{} open. A category marked suggested has not been set by anyone.", hits.len()) } else if blank { format!("{} on this phone, newest first", v.len()) } else { match hits.len() { 0 => "Nobody on this phone matches.".to_string(), 1 => "1 match".into(), n => format!("{n} matches") } }}</p>
                <div class="records">{hits.into_iter().take(60).map(|(i, e)| { let (id, c) = v[i].clone(); view! { <RecordRow id=id c=c why=None suggested=e/> } }).collect_view()}</div>
            }.into_any()
        }}
    }
}
