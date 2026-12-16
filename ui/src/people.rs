//! Who the casualty is, and the unit roster.
use crate::{app::*, backend::call, icon, lens, mark, native, pick::{self, PickField}};
use base64::Engine;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use crate::talk::Dictate;
use taccare_core::api::RosterSet;
use taccare_core::spoken::Say;
use taccare_core::content::{BLOOD_TYPES, SERVICES};
use taccare_core::roster::{self, Field, Grid, Parsed, Person};
use taccare_core::timers::form_date;
use taccare_core::*;
use wasm_bindgen::JsCast;

pub fn attach(a: App, p: &Person, method: Method) {
    a.record_all(vec![(None, Body::Identity { id: p.identity.clone() })], method, true);
    a.sheet.set(None);
}

fn person_line(p: &Person) -> String {
    let i = &p.identity;
    [i.rank.clone(), i.unit.clone(), i.last4.as_ref().map(|l| format!("last 4 {l}")), i.blood.as_ref().map(|b| format!("{b} from roster"))].into_iter().flatten().collect::<Vec<_>>().join(", ")
}

#[component]
pub fn PersonRow(p: Person, #[prop(into)] go: Callback<Person>) -> impl IntoView {
    let q = p.clone();
    view! { <button class="person" on:click=move |_| go.run(q.clone())><b>{p.identity.display().unwrap_or_default()}</b><small>{person_line(&p)}</small></button> }
}

#[component]
pub fn Identify() -> impl IntoView {
    let a = app();
    let q = RwSignal::new(String::new());
    let online = RwSignal::new(false);
    spawn_local(async move { if let Ok(Some(s)) = call::<Option<taccare_core::api::Server>>("secret_get", json!({"k": "server"})).await { let _ = online.try_set(!s.url.is_empty()); } });
    let (far, asking) = (RwSignal::new(None::<Result<Vec<Identity>, String>>), RwSignal::new(false));
    let people = StoredValue::new(a.rosters.with_untracked(|r| r.iter().flat_map(|r| r.people.clone()).collect::<Vec<_>>()));
    let set = move |f: fn(&mut Identity, String), v: String| {
        let v = v.trim().to_string();
        if v.is_empty() {
            return;
        }
        let mut id = Identity::default();
        f(&mut id, v);
        a.record(Body::Identity { id });
    };
    let text = move |label: &'static str, get: fn(&Identity) -> Option<String>, put: fn(&mut Identity, String), numeric: bool| view! {
        <div class="voiced"><label class="field"><span>{label}</span><input type="text" autocomplete="off" inputmode=if numeric { "numeric" } else { "text" } prop:value=move || a.card.with(|c| get(&c.identity).unwrap_or_default())
            on:change=move |e| { let v = event_target_value(&e); if Some(v.trim().to_string()) != a.card.with_untracked(|c| get(&c.identity)) { set(put, v) } }/></label><Dictate kind=if numeric { Say::Digits } else { Say::Name } put=Callback::new(move |v| set(put, v))/></div>
    };
    let pick = move |opts: &'static [&'static str], get: fn(&Identity) -> Option<String>, put: fn(&mut Identity, String)| opts.iter().map(|s| mark(*s, move || if a.card.with(|c| get(&c.identity).as_deref() == Some(*s)) { "on" } else { "" }, move || set(put, (*s).into()))).collect_view();
    view! {
        <div class="inline">
            <div class="voiced grow"><label class="field"><span>"Find on roster"</span><input type="search" autocomplete="off" placeholder="Name or ID" prop:value=move || q.get() on:input=move |e| { q.set(event_target_value(&e)); far.set(None); }/></label><Dictate kind=Say::Text put=Callback::new(move |v| { q.set(v); far.set(None); })/></div>
            <button class="act scan" on:click=move |_| a.sheet.set(Some(Sheet::Scan))>{icon("scan")}"Scan"</button>
        </div>
        {move || {
            let query = q.get();
            if people.with_value(|p| p.is_empty()) {
                return view! { <p class="hint">"No roster loaded. "<button class="link" on:click=move |_| a.sheet.set(Some(Sheet::Roster))>"Load one"</button></p> }.into_any();
            }
            if query.trim().is_empty() { return ().into_any(); }
            let hits: Vec<Person> = people.with_value(|p| roster::search(p, &query, 20).into_iter().cloned().collect());
            if hits.is_empty() { view! { <p class="hint">"Nobody on the roster matches."</p> }.into_any() } else {
                view! { <div class="people">{hits.into_iter().map(|p| view! { <PersonRow p=p go=Callback::new(move |p: Person| attach(a, &p, Method::Roster))/> }).collect_view()}</div> }.into_any()
            }
        }}
        {move || (online.get() && q.with(|q| q.trim().len() > 1) && !a.prefs.with(|p| p.radio_silent)).then(|| view! {
            <button class="wide" disabled=move || asking.get() on:click=move |_| { let s = q.get_untracked(); asking.set(true); spawn_local(async move {
                let r = call::<Vec<Identity>>("people_search", json!({"q": s})).await;
                // Typing again while it was asking makes this answer out of date.
                if q.try_get_untracked().is_some_and(|now| now == s) { far.set(Some(r)); }
                let _ = asking.try_set(false);
            }) }>{move || if asking.get() { "Asking the server" } else { "Look on the server" }}</button>
        })}
        {move || far.get().map(|r| match r {
            Err(m) => view! { <p class="hint" role="status">{m}</p> }.into_any(),
            Ok(v) if v.is_empty() => view! { <p class="hint" role="status">"Nobody on the server matches."</p> }.into_any(),
            Ok(v) => view! { <div class="people">{v.into_iter().map(|identity| { let p = Person { id: String::new(), identity, low_titer_o: None, titer_date: None }; view! { <PersonRow p=p go=Callback::new(move |p: Person| attach(a, &p, Method::Roster))/> } }).collect_view()}</div> }.into_any(),
        })}
        <div class="pair">
            {text("Last name", |i| i.last.clone(), |i, v| i.last = Some(v.to_uppercase()), false)}
            {text("First name", |i| i.first.clone(), |i, v| i.first = Some(v.to_uppercase()), false)}
            {text("Last 4", |i| i.last4.clone(), |i, v| i.last4 = Some(v.chars().filter(char::is_ascii_digit).take(4).collect()), true)}
            <PickField label="Rank" show=Signal::derive(move || a.card.with(|c| c.identity.rank.clone()).unwrap_or_default()) open=Callback::new(move |_| { let i = a.card.with_untracked(|c| c.identity.clone()); let s = i.service.unwrap_or_else(|| a.profile.with_untracked(|p| p.service.clone())); a.pick.set(Some(pick::ranks(i.rank.unwrap_or_default(), &s, Callback::new(move |v: Vec<String>| for r in v { set(|i, v| i.rank = Some(v.to_uppercase()), r) })))) })/>
            <div class="span2">{text("DoD ID number", |i| i.dod_id.clone(), |i, v| i.dod_id = Some(v.chars().filter(char::is_ascii_digit).collect()), true)}</div>
            <div class="span2"><PickField label="Unit" show=Signal::derive(move || a.card.with(|c| c.identity.unit.clone()).unwrap_or_default()) open=Callback::new(move |_| { let i = a.card.with_untracked(|c| c.identity.clone()); let s = i.service.unwrap_or_else(|| a.profile.with_untracked(|p| p.service.clone())); a.pick.set(Some(pick::unit(a, i.unit.unwrap_or_default(), &s, Callback::new(move |v: Vec<String>| for u in v { set(|i, v| i.unit = Some(v), u) })))) })/></div>
        </div>
        <h3>"Sex"</h3><div class="grid2">{pick(&["M", "F"], |i| i.sex.clone(), |i, v| i.sex = Some(v))}</div>
        <PickField label="Allergies" show=Signal::derive(move || a.card.with(|c| c.identity.allergies.clone()).unwrap_or_default()) hint="NKDA, or choose" open=Callback::new(move |_| {
            let now = a.card.with_untracked(|c| c.identity.allergies.clone()).unwrap_or_default().split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            a.pick.set(Some(pick::allergies(now, Callback::new(move |v: Vec<String>| set(|i, v| i.allergies = Some(v), v.join(", "))))));
        })/>
        <h3>"Blood type"<small>"not proof of type for transfusion"</small></h3><div class="grid4">{pick(BLOOD_TYPES, |i| i.blood.clone(), |i, v| i.blood = Some(v))}</div>
        <h3>"Service"</h3><div class="grid3">{pick(SERVICES, |i| i.service.clone(), |i, v| i.service = Some(v))}</div>
        {move || a.card.with(|c| !c.identity.is_empty()).then(|| view! { <button class="wide remove" on:click=move |_| a.record(Body::IdentityCleared)>"Wrong person: remove identity"</button> })}
    }
}

/// File, paste or photo in; a short list of questions; then loaded.
#[component]
pub fn RosterSheet() -> impl IntoView {
    let a = app();
    let parsed = RwSignal::new(None::<Parsed>);
    let grids = StoredValue::new(Vec::<(String, Grid)>::new());
    let name = RwSignal::new(String::new());
    let paste = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let fixing = RwSignal::new(false);
    // What the AI thinks unknown columns are. A tap takes it; the values always come from the file.
    let hints = RwSignal::new(BTreeMap::<usize, Field>::new());
    let maps = StoredValue::new(HashMap::<String, BTreeMap<usize, Field>>::new());
    spawn_local(async move {
        if let Ok(Some(m)) = call::<Option<HashMap<String, BTreeMap<usize, Field>>>>("secret_get", json!({"k": "roster_maps"})).await {
            maps.set_value(m);
        }
    });
    let read = move |n: String, g: Vec<(String, Grid)>| {
        match roster::parse_best(&g, &maps.get_value()) {
            Some((i, p)) => {
                let keep = g[i].clone();
                hints.set(BTreeMap::new());
                // Columns with no heading, and those whose heading the fixed rules do not know.
                let odd: Vec<usize> = p.unsure.iter().map(|u| u.0).chain(p.header.iter().enumerate().filter(|(_, h)| !h.is_empty() && p.ignored.contains(h)).map(|x| x.0)).take(8).collect();
                if a.ai_now() && !odd.is_empty() {
                    let taken: Vec<Field> = p.mapping.values().copied().collect();
                    let cell = |r: &Vec<String>, i: usize| r.get(i).map(|v| v.trim().to_string()).unwrap_or_default();
                    let cols: Vec<(usize, String, Vec<String>)> = odd.into_iter().map(|i| {
                        let head = p.header.get(i).cloned().unwrap_or_default();
                        let v = keep.1.iter().rev().map(|r| cell(r, i)).filter(|v| !v.is_empty() && *v != head).take(3).map(|v| v.chars().take(30).collect()).collect();
                        (i, head, v)
                    }).collect();
                    spawn_local(async move { if let Ok(m) = call::<BTreeMap<usize, Field>>("ai_columns", json!({"cols": cols, "taken": taken})).await { let _ = hints.try_set(m); } });
                }
                grids.set_value(vec![keep]);
                name.set(n);
                parsed.set(Some(p));
            }
            None => a.error.set(Some("No people found in that file. Check that it has a row for each person.".into())),
        }
        busy.set(false);
    };
    let file = move |e: web_sys::Event| {
        let input: web_sys::HtmlInputElement = e.target().unwrap().unchecked_into();
        let Some(f) = input.files().and_then(|f| f.get(0)) else { return };
        busy.set(true);
        let n = f.name();
        spawn_local(async move {
            let b = native::file_b64(&f).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            input.set_value("");
            let mime = f.type_();
            if mime.starts_with("image/") || n.to_lowercase().ends_with(".pdf") {
                match lens::read_table(&b, &mime).await {
                    Ok(g) => read(n, vec![("Page".into(), g)]),
                    Err(e) => { busy.set(false); a.error.set(Some(e)) }
                }
                return;
            }
            let bytes = base64::engine::general_purpose::STANDARD.decode(b).unwrap_or_default();
            match roster::grids_from_file(&n, &bytes) {
                Ok(g) => read(n, g),
                Err(e) => { busy.set(false); a.error.set(Some(e)) }
            }
        });
    };
    let load = move |_| {
        let Some(p) = parsed.get_untracked() else { return };
        maps.update_value(|m| { m.insert(p.fingerprint.clone(), p.mapping.clone()); });
        a.send("secret_put", json!({"k": "roster_maps", "v": maps.get_value()}));
        let now = now_ms();
        let set = RosterSet { name: name.get_untracked(), loaded: now, expires: now + 30 * 86_400_000, people: p.rows.into_iter().map(|r| r.person).collect() };
        let mut all = a.rosters.get_untracked();
        all.retain(|r| r.name != set.name);
        all.push(set);
        a.save_rosters(all);
        parsed.set(None);
        native::buzz(40);
    };
    view! {
        {move || match parsed.get() {
            None => view! {
                <p class="lead">"Load your unit before the mission. Then a casualty's name is one tap."</p>
                <div class="list">
                    <label class="file">"Choose a file"<small>"Excel, CSV, Word, PDF, or a photo of a printed list"</small><input type="file" accept=".xlsx,.xls,.csv,.tsv,.txt,.docx,.pdf,image/*" on:change=file/></label>
                    <button on:click=move |_| paste.set(Some(String::new()))>"Paste a list"</button>
                    <button on:click=move |_| a.send("share_template", json!({}))>"Share the blank template"<small>"The layout to ask units for"</small></button>
                </div>
                {move || busy.get().then(|| view! { <p role="status">"Reading the file"</p> })}
                {move || paste.get().map(|_| view! {
                    <label class="field"><span>"Paste here"</span><textarea rows="8" on:input=move |e| paste.set(Some(event_target_value(&e)))></textarea></label>
                    <button class="confirm" on:click=move |_| { let t = paste.get_untracked().unwrap_or_default(); read("Pasted list".into(), vec![("Pasted".into(), roster::grid_from_text(&t))]); paste.set(None) }>"Read it"</button>
                })}
                {move || a.rosters.get().into_iter().map(|r| { let n = r.name.clone(); view! {
                    <div class="loaded"><div><b>{r.name.clone()}</b><small>{format!("{} people, loaded {}, expires {}", r.people.len(), form_date(r.loaded, a.offset()), form_date(r.expires, a.offset()))}</small></div>
                    <button class="plain" on:click=move |_| { let mut all = a.rosters.get_untracked(); all.retain(|x| x.name != n); a.save_rosters(all) }>"Remove"</button></div>
                } }).collect_view()}
            }.into_any(),
            Some(p) => {
                let (ready, total) = (p.ready(), p.rows.len());
                let old: Vec<Person> = a.rosters.with_untracked(|r| r.iter().find(|r| r.name == name.get_untracked()).map(|r| r.people.clone()).unwrap_or_default());
                let d = (!old.is_empty()).then(|| roster::diff(&old, &p.rows.iter().map(|r| r.person.clone()).collect::<Vec<_>>()));
                let problems: Vec<_> = p.rows.iter().enumerate().filter(|(_, r)| !r.flags.is_empty()).map(|(i, r)| (i, r.clone())).collect();
                let cols: Vec<(usize, String)> = (0..p.header.len().max(p.mapping.keys().max().map_or(0, |m| m + 1)).max(p.unsure.iter().map(|u| u.0 + 1).max().unwrap_or(0))).map(|i| (i, p.header.get(i).filter(|h| !h.is_empty()).cloned().or(p.unsure.iter().find(|u| u.0 == i).map(|u| format!("Column {}: {}", i + 1, u.1))).unwrap_or_else(|| format!("Column {}", i + 1)))).collect();
                let map = p.mapping.clone();
                view! {
                    <p class="lead">{format!("{}: {total} people", name.get_untracked())}</p>
                    <div class="tally"><span><b>{ready}</b>" ready"</span><span class:unsure=ready < total><b>{total - ready}</b>" to check"</span><span><b>{p.skipped}</b>" rows skipped"</span></div>
                    {d.map(|d| view! { <p class="hint">{format!("Compared with the roster already loaded: {} added, {} changed, {} removed.", d.added, d.changed, d.removed.len())}</p> })}
                    {(p.full_ssn_cut > 0).then(|| view! { <p class="hint">{format!("{} full Social Security numbers were cut to the last four. The full numbers were not kept.", p.full_ssn_cut)}</p> })}
                    {(!p.ignored.is_empty()).then(|| view! { <p class="hint">{format!("Not kept: {}", p.ignored.join(", "))}</p> })}
                    {(!p.unsure.is_empty()).then(|| view! { <p class="hint">"Some columns were not recognized. Use Fix columns if they matter."</p> })}
                    {move || { let h = hints.get(); let p = parsed.get_untracked(); h.into_iter().filter_map(|(i, f)| { let p = p.as_ref()?; let head = p.header.get(i).filter(|h| !h.is_empty()).cloned().or(p.unsure.iter().find(|u| u.0 == i).map(|u| u.1.clone()))?; Some(view! { <div class="guess"><b>{format!("Is \u{201c}{head}\u{201d} the {}?", f.label().to_lowercase())}</b>
                        <button class="yes" on:click=move |_| { let Some(mut p) = parsed.get_untracked() else { return }; p.mapping.retain(|_, x| *x != f); p.mapping.insert(i, f); let fixed = HashMap::from([(p.fingerprint.clone(), p.mapping.clone())]); hints.update(|h| { h.remove(&i); }); parsed.set(Some(grids.with_value(|g| roster::parse(&g[0].1, &fixed)))); }>"Yes"</button>
                        <button on:click=move |_| hints.update(|h| { h.remove(&i); })>"No"</button></div> }) }).collect_view() }}
                    <div class="problems">{problems.into_iter().map(|(i, r)| view! {
                        <div class="problem"><b>{r.person.identity.display().unwrap_or_else(|| format!("Row {}", r.line))}</b>
                            {r.flags.into_iter().enumerate().map(|(f, flag)| view! { <p>{flag.message.clone()}
                                {flag.suggestion.clone().map(|s| { let v = s.clone(); view! { <button on:click=move |_| parsed.update(|p| if let Some(p) = p { roster::fix(&mut p.rows[i], f, &v) })>{format!("Use {s}")}</button> } })}
                                <button class="plain" on:click=move |_| parsed.update(|p| if let Some(p) = p { p.rows[i].flags.remove(f); })>{if flag.suggestion.is_some() { "Leave blank" } else { "OK" }}</button>
                            </p> }).collect_view()}
                        </div>
                    }).collect_view()}</div>
                    {move || fixing.get().then(|| cols.iter().map(|(i, h)| { let i = *i; let cur = map.get(&i).copied(); view! {
                        <label class="field"><span>{h.clone()}</span><select on:change=move |e| {
                            let v = event_target_value(&e);
                            let f = Field::PICKABLE.into_iter().find(|f| f.label() == v);
                            let Some(mut p) = parsed.get_untracked() else { return };
                            if let Some(f) = f { p.mapping.retain(|_, x| *x != f); p.mapping.insert(i, f); } else { p.mapping.remove(&i); }
                            let fixed = HashMap::from([(p.fingerprint.clone(), p.mapping.clone())]);
                            parsed.set(Some(grids.with_value(|g| roster::parse(&g[0].1, &fixed))));
                        }><option selected=cur.is_none()>"Ignore"</option>{Field::PICKABLE.into_iter().map(|f| view! { <option selected=cur == Some(f)>{f.label()}</option> }).collect_view()}</select></label>
                    } }).collect_view())}
                    <button class="confirm stick" on:click=load>{format!("Load {total}")}</button>
                    <div class="grid2"><button class="act" on:click=move |_| fixing.update(|f| *f = !*f)>"Fix columns"</button><button class="act" on:click=move |_| parsed.set(None)>"Cancel"</button></div>
                }.into_any()
            }
        }}
    }
}
