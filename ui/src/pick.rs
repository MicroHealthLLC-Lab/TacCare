//! The one searchable list behind every dropdown: tap a row, or type to narrow it.
//! A missing value can be added, in the spelling the rest of the list uses.
use crate::{app::*, icon, native};
use leptos::prelude::*;
use taccare_core::{content::*, units};

#[derive(Clone, PartialEq)]
pub struct Opt {
    pub value: String,
    pub label: String,
    pub hint: String,
    pub group: &'static str,
}

#[derive(Clone)]
pub struct Pick {
    pub title: &'static str,
    pub opts: Vec<Opt>,
    pub now: Vec<String>,
    pub multi: bool,
    /// What a new entry is called, or None when the list is closed.
    pub add: Option<&'static str>,
    pub unit: bool,
    pub go: Callback<Vec<String>>,
}

pub fn opt(value: &str, label: &str, hint: &str, group: &'static str) -> Opt {
    Opt { value: value.into(), label: label.into(), hint: hint.into(), group }
}
fn plain(list: &[&str], group: &'static str) -> Vec<Opt> {
    list.iter().map(|s| opt(s, s, "", group)).collect()
}

pub fn roles(now: String, go: Callback<Vec<String>>) -> Pick {
    Pick { title: "Your role", opts: ROLES.iter().map(|(k, t)| opt(k, t, "", "")).collect(), now: vec![now], multi: false, add: None, unit: false, go }
}
pub fn services(now: String, go: Callback<Vec<String>>) -> Pick {
    Pick { title: "Service", opts: SERVICE_NAMES.iter().map(|(k, t)| opt(k, t, k, "")).collect(), now: vec![now], multi: false, add: None, unit: false, go }
}
pub fn ranks(now: String, service: &str, go: Callback<Vec<String>>) -> Pick {
    let mut all: Vec<_> = RANKS.iter().collect();
    all.sort_by_key(|r| r.0 != service);
    let opts = all.into_iter().flat_map(|(s, r)| { let g = SERVICE_NAMES.iter().find(|x| x.0 == *s).map_or("", |x| x.1); r.iter().map(move |(k, t)| opt(k, k, t, g)) }).collect();
    Pick { title: "Rank", opts, now: vec![now], multi: false, add: Some("rank"), unit: false, go }
}
pub fn allergies(now: Vec<String>, go: Callback<Vec<String>>) -> Pick {
    let mut opts = vec![opt(NKDA, "No known drug allergies", NKDA, "")];
    opts.extend(plain(ALLERGIES, "Allergic to"));
    opts.extend(now.iter().filter(|n| *n != NKDA && !ALLERGIES.contains(&n.as_str())).map(|n| opt(n, n, "", "Allergic to")));
    Pick { title: "Allergies", opts, now, multi: true, add: Some("allergy"), unit: false, go }
}
pub fn mechanisms(go: Callback<Vec<String>>) -> Pick {
    Pick { title: "What happened?", opts: plain(MORE_MECHANISMS, ""), now: vec![], multi: false, add: Some("mechanism"), unit: false, go }
}
pub fn notes(go: Callback<Vec<String>>) -> Pick {
    Pick { title: "Add a note", opts: plain(NOTES, ""), now: vec![], multi: false, add: Some("note"), unit: false, go }
}
pub fn drugs(class: Option<taccare_core::MedClass>, go: Callback<Vec<String>>) -> Pick {
    let mut names: Vec<&str> = OTHER_MEDS.iter().chain(DRUG_NAMES).filter(|d| class.is_none_or(|c| c == d.1)).map(|d| d.0).chain(MEDS.iter().filter(|m| class.is_none_or(|c| c == m.class)).map(|m| m.name)).collect();
    names.sort_unstable();
    names.dedup();
    Pick { title: "Drug", opts: plain(&names, ""), now: vec![], multi: false, add: Some("drug"), unit: false, go }
}
pub fn unit(a: App, now: String, service: &str, go: Callback<Vec<String>>) -> Pick {
    let (own, roster) = a.known_units();
    let mut opts = Vec::new();
    opts.extend(own.iter().map(|u| opt(u, u, "", "Used on this phone")));
    opts.extend(roster.iter().map(|u| opt(u, u, "", "On your roster")));
    let mut list: Vec<_> = units::STARTER.iter().filter(|s| !own.iter().chain(&roster).any(|o| o == s.name)).collect();
    list.sort_by_key(|s| s.service != service);
    opts.extend(list.into_iter().map(|s| opt(s.name, s.name, s.full, SERVICE_NAMES.iter().find(|x| x.0 == s.service).map_or("", |x| x.1))));
    Pick { title: "Unit", opts, now: vec![now], multi: false, add: Some("unit"), unit: true, go }
}

/// A labelled field that opens a list. `show` is what it holds now.
#[component]
pub fn PickField(label: &'static str, #[prop(into)] show: Signal<String>, #[prop(optional)] hint: &'static str, #[prop(into, optional)] bad: Signal<bool>, open: Callback<()>) -> impl IntoView {
    view! {
        <div class="field pf">
            <span>{label}</span>
            <button type="button" class="pick" class:bad=move || bad.get() aria-haspopup="listbox" aria-label=move || { let s = show.get(); if s.is_empty() { format!("{label}: choose") } else { format!("{label}: {s}") } } on:click=move |_| open.run(())>
                <b class:none=move || show.with(String::is_empty)>{move || { let s = show.get(); if !s.is_empty() { s } else if hint.is_empty() { "Choose".into() } else { hint.into() } }}</b>{icon("down")}
            </button>
        </div>
    }
}

fn starts(q: &str, o: &Opt) -> bool {
    let hay = format!("{} {} {}", o.label, o.hint, o.value).to_lowercase();
    q.to_lowercase().split_whitespace().all(|w| hay.split(|c: char| !c.is_alphanumeric()).any(|h| h.starts_with(w)))
}

#[component]
pub fn PickHost(pick: Pick) -> impl IntoView {
    let a = app();
    let q = RwSignal::new(String::new());
    let chosen = RwSignal::new(pick.now.iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>());
    let parent = RwSignal::new(None::<units::Unit>);
    let Pick { title, opts, multi, add, unit, go, .. } = pick;
    let opts = RwSignal::new(opts);
    let close = move || a.pick.set(None);
    let done = move |v: Vec<String>| { native::buzz(10); a.pick.set(None); go.run(v) };
    let take = move |v: String| {
        if multi {
            native::buzz(10);
            chosen.update(|c| {
                if let Some(i) = c.iter().position(|x| *x == v) { c.remove(i); } else {
                    // "No known allergies" and an allergy cannot both be true.
                    if v == NKDA { c.clear() } else { c.retain(|x| x != NKDA) }
                    c.push(v);
                }
            });
        } else if let Some(p) = units::STARTER.iter().find(|s| unit && s.name == v && s.parts != units::Parts::None) {
            native::buzz(10);
            parent.set(Some(*p));
        } else {
            done(vec![v]);
        }
    };
    let names = move || opts.with_untracked(|o| o.iter().map(|o| o.value.clone()).collect::<Vec<_>>());
    let row = move |o: Opt, own: bool| {
        let (v, v2, v3) = (o.value.clone(), o.value.clone(), o.value.clone());
        view! {
            <div class="opt-row">
                <button class="opt" role="option" class:on=move || chosen.with(|c| c.contains(&v)) aria-selected=move || chosen.with(|c| c.contains(&v2)).to_string() on:click=move |_| take(o.value.clone())>
                    <span><b>{o.label.clone()}</b>{(!o.hint.is_empty()).then(|| view! { <small>{o.hint.clone()}</small> })}</span>{icon("check")}
                </button>
                {own.then(|| { let v = v3.clone(); view! { <button class="opt-x" aria-label=format!("Remove {v} from the list") on:click=move |_| { a.drop_unit(&v); opts.update(|o| o.retain(|o| o.value != v)) }>{icon("close")}</button> } })}
            </div>
        }
    };
    let body = move || {
        if let Some(p) = parent.get() {
            return view! { <UnitParts parent=p done=Callback::new(move |v: String| done(vec![v]))/> }.into_any();
        }
        let s = q.get();
        let s = s.trim().to_string();
        let mut hits: Vec<Opt> = opts.with(|o| o.iter().filter(|o| s.is_empty() || starts(&s, o) || (unit && units::matches(&s, &o.value, &o.hint))).cloned().collect());
        // "1-75" is the start of a listed unit, not a new one.
        let mut partial = false;
        if unit {
            for n in units::spelled(&s).into_iter().rev() {
                partial = true; if !hits.iter().any(|h| h.value == n) { hits.insert(0, opt(&n, &n, "", "Best match")); }
            }
        }
        let known = names();
        let new = if unit { units::canon(&s, known.iter().map(String::as_str)) } else { s.clone() };
        let exists = hits.iter().any(|h| h.value.eq_ignore_ascii_case(&new) || h.label.eq_ignore_ascii_case(&new));
        let near: Vec<Opt> = if unit { units::near(&s, known.iter().map(String::as_str)).into_iter().filter(|n| !hits.iter().any(|h| h.value == *n)).map(|n| opt(&n, &n, "", "Did you mean")).collect() } else { vec![] };
        hits.extend(near);
        let empty = hits.is_empty();
        let mut last = "";
        let rows = hits.into_iter().map(|o| {
            let head = (o.group != last).then_some(o.group);
            last = o.group;
            let own = o.group == "Used on this phone";
            view! { {head.filter(|h| !h.is_empty()).map(|h| view! { <h3>{h}</h3> })}{row(o, own)} }
        }).collect_view();
        view! {
            <div class="opts" role="listbox" aria-label=title aria-multiselectable=multi.to_string()>{rows}</div>
            {(empty && add.is_none()).then(|| view! { <p class="hint">"Nothing on the list matches."</p> })}
            {add.filter(|_| !new.is_empty() && !exists && !partial).map(|noun| { let n = new.clone(); view! {
                <button class="opt-add" on:click=move |_| {
                    if unit { a.add_unit(&n) }
                    if multi { opts.update(|o| o.push(opt(&n, &n, "", "Allergic to"))); take(n.clone()); q.set(String::new()) } else { done(vec![n.clone()]) }
                }>{icon("plus")}<span><b>{format!("Add {new}")}</b><small>{if unit { "New unit. It stays on this phone's list.".to_string() } else { format!("Not on the list. Use it as a new {noun}.") }}</small></span></button>
            } })}
        }.into_any()
    };
    view! {
        <div class="veil top-veil" on:click=move |_| close()></div>
        <section class="sheet picker" role="dialog" aria-modal="true" aria-label=title>
            <header>
                {move || parent.get().map(|_| view! { <button class="tool" aria-label="Back to the list" on:click=move |_| parent.set(None)>{icon("back")}</button> })}
                <h2>{move || parent.get().map_or(title.to_string(), |p| p.full.to_string())}</h2>
                <button class="tool" aria-label="Close the list" on:click=move |_| close()>{icon("close")}</button>
            </header>
            {move || (parent.get().is_none() && (add.is_some() || opts.with_untracked(|o| o.len() > 12))).then(|| view! {
                <label class="find">{icon("search")}<input type="search" autocomplete="off" autocapitalize="off" spellcheck="false" enterkeyhint="search" aria-label=format!("Search {}", title.to_lowercase()) placeholder=if unit { "Search, such as 1-75 or ranger" } else if add.is_some() { "Search or add" } else { "Search" } prop:value=move || q.get() on:input=move |e| q.set(event_target_value(&e))/><crate::talk::Dictate kind=taccare_core::spoken::Say::Text put=Callback::new(move |v| q.set(v))/></label>
            })}
            <div class="sheet-body">{body}</div>
            {multi.then(|| view! { <div class="foot"><button class="confirm" on:click=move |_| done(chosen.get_untracked())>{move || match chosen.with(Vec::len) { 0 => "Close".to_string(), n => format!("Save {n}") }}</button></div> })}
        </section>
    }
}

/// After a regiment or group: which battalion, which company. Both are optional.
#[component]
fn UnitParts(parent: units::Unit, done: Callback<String>) -> impl IntoView {
    let (bn, co) = (RwSignal::new(None::<u8>), RwSignal::new(None::<&'static str>));
    let name = move || units::build(&parent, bn.get(), co.get());
    view! {
        <p class="built" aria-live="polite">{name}</p>
        <h3>"Battalion"</h3>
        <div class="chipset six">{(1..=6u8).map(|n| view! { <button class:on=move || bn.get() == Some(n) aria-pressed=move || (bn.get() == Some(n)).to_string() on:click=move |_| bn.set(if bn.get_untracked() == Some(n) { None } else { Some(n) })>{n.to_string()}</button> }).collect_view()}</div>
        <h3>"Company"</h3>
        <div class="chipset">{units::COMPANIES.iter().map(|c| view! { <button class:on=move || co.get() == Some(*c) aria-pressed=move || (co.get() == Some(*c)).to_string() on:click=move |_| co.set(if co.get_untracked() == Some(*c) { None } else { Some(*c) })>{c.trim_end_matches(" Co")}</button> }).collect_view()}</div>
        <button class="confirm" on:click=move |_| done.run(units::build(&parent, bn.get_untracked(), co.get_untracked()))>{move || format!("Use {}", name())}</button>
    }
}
