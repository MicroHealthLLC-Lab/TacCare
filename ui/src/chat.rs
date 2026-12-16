//! Chat about the casualty on screen, and Walk me through. Answers come from this casualty's
//! record or from the TCCC Guidelines, and from nowhere else.
use crate::{app::*, backend::call, icon, native};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use taccare_core::api::{Quote, Said, Told};
use taccare_core::walk::{self, Heard, Kind, Number, Prompt, Walk};
use taccare_core::*;
use wasm_bindgen::{prelude::*, JsCast};

/// What the voice side is doing, shown at the top of the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Voice {
    Quiet,
    Speaking,
    Listening,
    Thinking,
    /// Waiting for "Hey TacCare".
    Asleep,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Turn {
    pub ask: String,
    pub told: Option<Told>,
    /// The AI's plainer wording: not asked for, on its way, or here.
    pub plain: Plain,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Plain {
    None,
    Coming,
    Here(String),
}

/// Everything Chat keeps between redraws. Lives in `App`.
#[derive(Clone, Copy)]
pub struct Talk {
    pub voice: RwSignal<Voice>,
    pub walking: RwSignal<bool>,
    pub turns: RwSignal<Vec<(String, Turn)>>,
    /// What was last understood or not, shown under the question.
    pub note: RwSignal<String>,
    /// Counts up with every new thing to say, so that an old one knows it was replaced.
    say: StoredValue<u32>,
    /// What the AI thinks was answered: the question, the answer's key and its words.
    pub guess: RwSignal<Option<(String, String, String)>>,
    awake: StoredValue<Ms>,
}
impl Talk {
    pub fn new() -> Talk {
        Talk { voice: RwSignal::new(Voice::Quiet), walking: RwSignal::new(false), turns: RwSignal::new(vec![]), note: RwSignal::new(String::new()), say: StoredValue::new(0), guess: RwSignal::new(None), awake: StoredValue::new(0) }
    }
}

const AWAKE: i64 = 20_000;

/// Read aloud, when the person wants that. The microphone stays shut meanwhile.
pub fn say(a: App, text: String) {
    speak(a, text, a.prefs.with_untracked(|p| p.speak))
}
fn speak(a: App, text: String, aloud: bool) {
    let n = a.chat.say.get_value() + 1;
    a.chat.say.set_value(n);
    if !aloud || text.is_empty() {
        a.chat.awake.set_value(now_ms() + AWAKE);
        return;
    }
    a.chat.voice.set(Voice::Speaking);
    native::mic_cancel();
    spawn_local(async move {
        let _ = call::<bool>("speak", json!({"text": text})).await;
        if a.chat.say.get_value() == n {
            a.chat.awake.set_value(now_ms() + AWAKE);
            a.chat.voice.set(Voice::Quiet);
        }
    });
}
pub fn hush(a: App) {
    a.chat.say.update_value(|n| *n += 1);
    if a.chat.voice.get_untracked() == Voice::Speaking {
        a.chat.voice.set(Voice::Quiet);
        a.send("hush", json!({}));
    }
    a.chat.awake.set_value(now_ms() + AWAKE);
}

fn state(a: App, track: bool) -> Walk {
    let role = a.profile.with_untracked(|p| p.role.clone());
    let cur = if track { a.cur.get() } else { a.cur.get_untracked() };
    let clock = move |m| a.time(m);
    let run = |r: &Vec<taccare_core::api::Rec>| r.iter().find(|r| Some(&r.id) == cur.as_ref()).map(|r| walk::state(&r.events, &role, now_ms(), &clock)).unwrap_or_default();
    if track { a.recs.with(run) } else { a.recs.with_untracked(run) }
}

pub fn begin(a: App, afresh: bool) {
    native::buzz(30);
    if afresh || !state(a, false).started {
        if let Some(e) = a.event(now_ms(), Method::Tap, true, Body::Walk { ask: walk::START.into(), pick: String::new(), wrote: vec![] }) {
            a.push(vec![e]);
        }
    }
    a.chat.note.set(String::new());
    a.chat.walking.set(true);
}
fn leave(a: App) {
    hush(a);
    a.chat.walking.set(false);
}

/// Write an answer and what it means for the card.
fn answer(a: App, p: &Prompt, pick: &str, method: Method) {
    a.chat.guess.set(None);
    let kind = a.prefs.with_untracked(|p| p.tq_type.clone());
    let sure = method == Method::Tap;
    let now = now_ms();
    let mut ev: Vec<Event> = p.writes(pick).into_iter().filter_map(|b| {
        let b = match b { Body::Tq { limb, action: TqAction::Applied, kind: None } => Body::Tq { limb, action: TqAction::Applied, kind: Some(kind.clone()) }, b => b };
        a.event(now, method, sure, b)
    }).collect();
    let wrote = ev.iter().map(|e| e.id.clone()).collect();
    ev.extend(a.event(now, method, true, Body::Walk { ask: p.id.clone(), pick: pick.into(), wrote }));
    native::buzz(if ev.len() > 1 { 40 } else { 15 });
    a.push(ev);
    a.chat.note.set(if sure { String::new() } else { format!("I heard: {}", p.label(pick)) });
}
fn back(a: App) {
    a.chat.guess.set(None);
    let Some((_, _, id)) = state(a, false).trail.last().cloned() else { return };
    let mut ids = match a.find(&id).map(|e| e.body) { Some(Body::Walk { wrote, .. }) => wrote, _ => vec![] };
    ids.push(id);
    a.chat.note.set("Took back the last answer.".into());
    a.void(ids);
}

/// Anything said or typed while Chat is open.
pub fn heard(a: App, text: &str, method: Method) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    if let Some(place) = a.chat.turns.with_untracked(|t| t.last().filter(|t| Some(&t.0) == a.cur.get_untracked().as_ref() && t.1.told.as_ref().is_some_and(|t| t.from == "pick")).map(|_| t.len() - 1)) {
        let w: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
        let w = w.trim().trim_start_matches("number ").trim_start_matches("the ").trim_end_matches(" one");
        if let Some(n) = [["one", "1", "first"], ["two", "2", "second"], ["three", "3", "third"]].iter().position(|x| x.contains(&w)) {
            return choose(a, place, n);
        }
    }
    if !a.chat.walking.get_untracked() {
        let low = text.to_lowercase();
        if ["walk me through", "walk me thru", "help me treat"].iter().any(|w| low.contains(w)) {
            return begin(a, false);
        }
        // "Find Garcia" looks through every record on this phone.
        if let Some(q) = ["find casualty ", "find patient ", "find record ", "find ", "look up ", "search for "].iter().find_map(|w| low.strip_prefix(w)) {
            return a.sheet.set(Some(Sheet::Find(q.trim_end_matches(['.', '?']).to_string())));
        }
        return ask(a, text.into());
    }
    let Some(p) = state(a, false).now else { return };
    // "Did you mean: Weak?" takes a yes or a no, or a better answer.
    if let Some((_, key, _)) = a.chat.guess.get_untracked().filter(|g| g.0 == p.id) {
        let w: String = text.to_lowercase().chars().filter(|c| c.is_alphabetic() || *c == ' ').collect();
        a.chat.guess.set(None);
        if ["yes", "yeah", "yep", "yup", "correct", "right", "affirmative", "that is right", "thats right", "yes i did", "yes it is", "roger"].contains(&w.trim()) {
            return answer(a, &p, &key, method);
        }
        if ["no", "nope", "negative", "wrong", "no i did not"].contains(&w.trim()) {
            a.chat.note.set("Say it again, or tap an answer.".into());
            return say(a, format!("Say it again. {}", p.title));
        }
    }
    match walk::hear(&p, text) {
        Heard::Pick(k) => {
            answer(a, &p, &k, method);
            // "Yes, left leg" answers two questions.
            if let Some(n) = state(a, false).now.filter(|n| n.id.ends_with(".where")) {
                if let Heard::Pick(k) = walk::hear(&n, text) {
                    answer(a, &n, &k, method);
                }
            }
        }
        Heard::Back => back(a),
        Heard::Repeat => speak(a, p.speech(), true),
        Heard::Stop => leave(a),
        Heard::Other => {
            let low = format!(" {} ", text.to_lowercase());
            if text.ends_with('?') || [" how ", " what ", " when ", " where ", " why ", " should ", " can i ", " do i ", " which "].iter().any(|w| low.contains(w)) {
                return ask(a, text.into());
            }
            let h = voice::parse(text);
            let items: Vec<_> = h.items.into_iter().filter(|i| i.need.is_none()).collect();
            if !items.is_empty() {
                let now = now_ms();
                let n = items.len();
                a.record_checked(items.into_iter().map(|i| (i.at(now, a.offset().unwrap_or(0)), i.body, i.warn)).collect(), Method::Voice, false);
                a.chat.note.set(format!("Added {n} to the card. Now this one."));
                return say(a, format!("Added to the card. {}", p.title));
            }
            if a.ai_now() && !p.choices.is_empty() {
                return guess(a, p, text.into());
            }
            again(a, &p, text);
        }
    }
}

fn again(a: App, p: &Prompt, text: &str) {
    a.chat.note.set(format!("I heard \u{201c}{text}\u{201d}. Say it again, or tap an answer."));
    say(a, format!("Say that again. {}", p.title));
}
/// The word lists did not know it. The AI may, but only a yes writes anything.
fn guess(a: App, p: Prompt, text: String) {
    a.chat.note.set(format!("I heard \u{201c}{text}\u{201d}. Working out what that means."));
    spawn_local(async move {
        let labels: Vec<String> = p.choices.iter().map(|c| c.label.clone()).collect();
        let n = call::<Option<usize>>("ai_answer", json!({"asked": p.title, "choices": labels, "said": text})).await.ok().flatten();
        // Answered by touch, or left, while it was thinking.
        if !a.chat.walking.get_untracked() || state(a, false).now.is_none_or(|q| q.id != p.id) {
            return;
        }
        let Some(c) = n.and_then(|n| p.choices.get(n)) else { return again(a, &p, &text) };
        a.chat.note.set(format!("I heard \u{201c}{text}\u{201d}."));
        a.chat.guess.set(Some((p.id.clone(), c.key.clone(), c.label.clone())));
        say(a, format!("Did you mean: {}?", c.label));
    });
}

/// The person says which passage was meant.
fn choose(a: App, place: usize, n: usize) {
    let Some((cur, turn)) = a.chat.turns.with_untracked(|t| t.get(place).cloned()) else { return };
    let Some(mut told) = turn.told.filter(|t| t.from == "pick" && n < t.passages.len()) else { return };
    let q = told.passages.remove(n);
    told.passages.insert(0, q.clone());
    told.from = "guide".into();
    told.can_ask = false;
    a.chat.turns.update(|t| t[place].1.told = Some(told));
    keep(a, &cur, &turn.ask, &q.lead, &q.cite);
    say(a, aloud(&q));
}
/// The topic first, so that a wrong match is heard at once.
fn aloud(q: &Quote) -> String {
    format!("{}. {}", q.title, q.lead.replace(['\n', '−', '§', '•'], " "))
}

/// A question. The record answers first, then the guidelines. The AI only rewords.
fn ask(a: App, q: String) {
    let Some(cur) = a.cur.get_untracked() else { return };
    let cards = || a.recs.with_untracked(|r| r.iter().map(|r| { let mut c = Card::build(&r.events); c.number = r.number; c }).collect::<Vec<_>>());
    let role = a.profile.with_untracked(|p| p.role.clone());
    if let Some(k) = ask::care(&q) {
        let text = a.card.with_untracked(|c| ask::cared(k, c, &role, now_ms()));
        a.chat.turns.update(|t| t.push((cur.clone(), Turn { ask: q.clone(), told: Some(Told { from: "care".into(), text: text.clone(), ..Default::default() }), plain: Plain::None })));
        keep(a, &cur, &q, &text, "");
        return say(a, text.lines().take(3).collect::<Vec<_>>().join(" "));
    }
    let known = ask::everyone(&q, &cards()).or_else(|| a.card.with_untracked(|c| ask::record(&q, c, now_ms(), a.offset())));
    let place = a.chat.turns.with_untracked(|t| t.len());
    let turn = |told| Turn { ask: q.clone(), told, plain: Plain::None };
    if let Some(text) = known {
        a.chat.turns.update(|t| t.push((cur.clone(), turn(Some(Told { from: "record".into(), text: text.clone(), ..Default::default() })))));
        keep(a, &cur, &q, &text, "");
        return say(a, text);
    }
    a.chat.turns.update(|t| t.push((cur.clone(), turn(None))));
    let record = a.card.with_untracked(|c| handoff::mist(c, a.offset()).iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n"));
    spawn_local(async move {
        let put = move |f: &dyn Fn(&mut Turn)| a.chat.turns.update(|t| if let Some(t) = t.get_mut(place) { f(&mut t.1) });
        let told = match call::<Told>("chat_find", json!({"question": q})).await {
            Ok(t) => t,
            Err(e) => Told { from: "no".into(), text: e, ..Default::default() },
        };
        let mut told = told;
        if told.can_ask {
            // What search has is on screen at once. The AI may settle it, unless the person did.
            put(&|t| t.told = Some(told.clone()));
            let about = a.card.with_untracked(|c| handoff::mist(c, None).into_iter().nth(1).map(|m| m.1).filter(|t| t != "Not recorded").unwrap_or_default());
            let better = call::<Option<Told>>("chat_understand", json!({"question": q, "about": about})).await.ok().flatten();
            let open = a.chat.turns.with_untracked(|t| t.get(place).is_some_and(|t| t.1.told.as_ref().is_some_and(|t| t.can_ask)));
            if !open { return }
            told = better.unwrap_or(Told { can_ask: false, ..told });
        }
        put(&|t| t.told = Some(told.clone()));
        if told.from == "pick" {
            let n = ["One", "Two", "Three"];
            return say(a, format!("Which do you mean? {}", told.passages.iter().zip(n).map(|(p, n)| format!("{n}: {}.", p.title)).collect::<Vec<_>>().join(" ")));
        }
        let (line, cite) = told.passages.first().filter(|_| told.from == "guide").map_or((told.text.clone(), String::new()), |p| (p.lead.clone(), p.cite.clone()));
        keep(a, &cur, &q, &line, &cite);
        // The guideline's own words are what is read aloud, at once. The AI can leave out a
        // condition, so its version only appears below them.
        say(a, if cite.is_empty() { line } else { aloud(&told.passages[0]) });
        if !told.can_word {
            return;
        }
        put(&|t| t.plain = Plain::Coming);
        let words = call::<Option<String>>("chat_words", json!({"question": q, "passages": told.passages, "record": record})).await.ok().flatten();
        put(&|t| t.plain = words.clone().map_or(Plain::None, Plain::Here));
    });
}
/// The question and answer stay with the casualty.
fn keep(a: App, casualty: &str, ask: &str, answer: &str, cite: &str) {
    if a.cur.get_untracked().as_deref() == Some(casualty) {
        if let Some(e) = a.event(now_ms(), Method::Tap, true, Body::Chat { ask: ask.into(), answer: answer.into(), cite: cite.into() }) {
            a.push(vec![e]);
        }
    }
}

/// "Hey TacCare", as whisper-tiny tends to write it. Gives back whatever came after.
fn woken(text: &str) -> Option<String> {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let w: Vec<&str> = t.split_whitespace().collect();
    let i = (0..w.len().min(4)).find(|i| matches!(w[*i], "hey" | "hay" | "hi" | "he" | "ok" | "okay" | "a" | "they"))?;
    let rest = &w[i + 1..];
    let one = ["taccare", "tackcare", "tachcare", "takecare", "tackair", "tacare", "tucker", "tackare", "takeair", "tackle"];
    let two = ["tac", "tack", "tech", "tak", "take", "tact", "talk", "attack", "tax", "tap"];
    let n = if rest.first().is_some_and(|x| one.contains(x)) { 1 } else if rest.len() > 1 && two.contains(&rest[0]) && matches!(rest[1], "care" | "here" | "hair" | "air" | "car" | "there" | "cair") { 2 } else { return None };
    Some(rest[n..].join(" "))
}

/// The words most likely to be said next, which helps whisper hear a one-word answer.
pub fn expect(a: App) -> Option<String> {
    if a.mode.get_untracked() != Mode::Chat {
        return None;
    }
    let asleep = a.prefs.with_untracked(|p| p.listen == "wake") && a.mic.get_untracked() == Mic::Off && now_ms() >= a.chat.awake.get_value();
    if asleep || !a.chat.walking.get_untracked() {
        return Some("Hey TacCare, when can the tourniquet come off? How much TXA do I give? What has been done so far?".into());
    }
    let p = state(a, false).now?;
    let c: Vec<String> = p.choices.iter().map(|c| c.label.clone()).collect();
    Some(format!("{} {}.{}", p.title, c.join(". "), if p.number.is_some() { " Ninety four. Eighty eight. Seven." } else { " Not sure. I can't. Done." }))
}

/// Listen until the person has spoken and stopped. `None` when nobody spoke.
async fn listen(a: App, alive: StoredValue<bool>, quiet: i64) -> Option<Said> {
    let (t0, last, spoke, floor, over) = (now_ms(), StoredValue::new(0i64), StoredValue::new(0u32), StoredValue::new(0.02f64), StoredValue::new(false));
    let f = Closure::<dyn Fn(f64)>::new(move |l: f64| {
        if over.try_get_value() != Some(false) {
            return;
        }
        a.level.set(l);
        let fl = floor.get_value();
        // The floor follows steady noise up slowly and down fast.
        floor.set_value(if l < fl { fl * 0.8 + l * 0.2 } else { fl * 0.985 + l * 0.015 });
        if l > (fl * 2.5).max(0.045) {
            last.set_value(now_ms());
            spoke.update_value(|n| *n += 1);
        }
    });
    if native::mic_start(f.as_ref().unchecked_ref()).await.is_err() {
        f.forget();
        a.set_prefs(|p| p.listen = "button".into());
        a.error.set(Some("The microphone is blocked. Allow it for TacCare in the phone's settings.".into()));
        return None;
    }
    let mine = move || alive.try_get_value() == Some(true) && a.chat.voice.get_untracked() != Voice::Speaking && a.mic.get_untracked() == Mic::Off && a.saying.get_untracked().is_none();
    let got = loop {
        sleep(60).await;
        let now = now_ms();
        if !mine() {
            break false;
        }
        if spoke.get_value() >= 2 && now - last.get_value() > quiet {
            break true;
        }
        if now - t0 > if spoke.get_value() >= 2 { 25_000 } else { 12_000 } {
            break spoke.get_value() >= 2;
        }
    };
    over.set_value(true);
    f.forget();
    a.level.set(0.0);
    if !got {
        // Someone else may already have the microphone: never take it from them.
        if a.mic.get_untracked() == Mic::Off && a.saying.get_untracked().is_none() {
            native::mic_cancel();
        }
        return None;
    }
    a.chat.voice.set(Voice::Thinking);
    native::buzz(15);
    let pcm = native::mic_stop().await.ok().and_then(|v| v.as_string()).unwrap_or_default();
    let s = call::<Said>("transcribe", json!({"pcm": pcm, "expect": expect(a)})).await.ok()?;
    (!s.text.is_empty()).then_some(s)
}

/// Hands-free. Runs while Chat is on screen and does nothing when the button is chosen.
fn hands_free(a: App, alive: StoredValue<bool>) {
    spawn_local(async move {
        while alive.try_get_value() == Some(true) {
            let how = a.prefs.with_untracked(|p| p.listen.clone());
            let busy = a.chat.voice.get_untracked() == Voice::Speaking || a.mic.get_untracked() != Mic::Off || a.saying.get_untracked().is_some() || a.sheet.with_untracked(Option::is_some) || a.pick.with_untracked(Option::is_some) || a.gate.get_untracked() != Gate::Open;
            if how == "button" || busy {
                if !busy && a.chat.voice.get_untracked() != Voice::Quiet {
                    a.chat.voice.set(Voice::Quiet);
                }
                sleep(200).await;
                continue;
            }
            let awake = how == "free" || now_ms() < a.chat.awake.get_value();
            a.chat.voice.set(if awake { Voice::Listening } else { Voice::Asleep });
            let t = listen(a, alive, if awake { 900 } else { 600 }).await;
            if alive.try_get_value() != Some(true) {
                break;
            }
            a.last_touch.set_value(if t.is_some() { now_ms() } else { a.last_touch.get_value() });
            if a.chat.voice.get_untracked() != Voice::Speaking {
                a.chat.voice.set(Voice::Quiet);
            }
            let Some(Said { text: t, sure }) = t else { continue };
            match woken(&t) {
                Some(rest) if rest.is_empty() => {
                    native::buzz(40);
                    say(a, if a.chat.walking.get_untracked() { state(a, false).now.map_or("Yes?".into(), |p| p.speech()) } else { "Yes?".into() });
                }
                Some(rest) => heard(a, &rest, Method::Voice),
                None if awake && sure => heard(a, &t, Method::Voice),
                None if awake && a.chat.walking.get_untracked() => a.chat.note.set(format!("I may have heard \u{201c}{t}\u{201d}. Say it again.")),
                None => {}
            }
        }
    });
}

#[component]
pub fn ChatView() -> impl IntoView {
    let a = app();
    let alive = StoredValue::new(true);
    hands_free(a, alive);
    on_cleanup(move || {
        alive.set_value(false);
        native::mic_cancel();
        hush(a);
        a.chat.voice.set(Voice::Quiet);
    });
    view! {
        <div class="chat">
            <div class="chat-top">
                <button class="ear" class:live=move || a.chat.voice.get() == Voice::Listening || a.mic.get() == Mic::On class:asleep=move || a.chat.voice.get() == Voice::Asleep style:--level=move || format!("{:.2}", a.level.get()) aria-label="How TacCare listens" on:click=move |_| if a.chat.voice.get_untracked() == Voice::Speaking { hush(a) } else { a.sheet.set(Some(Sheet::Voice)) }>
                    <i aria-hidden="true"></i>
                    <span role="status">{move || match (a.mic.get(), a.chat.voice.get()) {
                        (Mic::On | Mic::Starting, _) => "Listening",
                        (Mic::Working, _) | (_, Voice::Thinking) => "Working it out",
                        (_, Voice::Speaking) => "Speaking. Tap to stop.",
                        (_, Voice::Listening) => "Listening. Just talk.",
                        (_, Voice::Asleep) => "Say \u{201c}Hey TacCare\u{201d}",
                        (_, Voice::Quiet) => "Hold the microphone to talk",
                    }}</span>
                </button>
                <button class="tool" aria-label=move || if a.prefs.with(|p| p.speak) { "Turn the voice off" } else { "Turn the voice on" } aria-pressed=move || a.prefs.with(|p| p.speak).to_string() on:click=move |_| { let on = !a.prefs.with_untracked(|p| p.speak); if !on { hush(a) } a.set_prefs(|p| p.speak = on) }>{move || icon(if a.prefs.with(|p| p.speak) { "loud" } else { "mute" })}</button>
            </div>
            {move || if a.chat.walking.get() { view! { <WalkView/> }.into_any() } else { view! { <Thread/> }.into_any() }}
        </div>
    }
}

/// One question and what it was told.
#[component]
fn Bubble(turn: Turn, #[prop(optional)] place: usize) -> impl IntoView {
    let a = app();
    let open = move |q: Quote| move |_| a.sheet.set(Some(Sheet::Guide(vec![q.clone()])));
    view! {
        <p class="mine">{turn.ask}</p>
        {match turn.told {
            None => view! { <div class="told wait" role="status"><p>"Looking it up"</p></div> }.into_any(),
            Some(t) if t.from == "guide" => {
                let first = t.passages.first().cloned().unwrap_or_default();
                let more: Vec<Quote> = t.passages.iter().skip(1).cloned().collect();
                let here = a.card.with_untracked(|c| advice::here(c, &first.cite, now_ms()));
                view! {
                    <div class="told quoted">
                        <blockquote>{first.lead.clone()}</blockquote>
                        <button class="cite" on:click=open(first.clone())><b>{first.title.clone()}</b><span>{format!("TCCC {}", first.cite)}</span></button>
                        {(!here.is_empty()).then(|| view! { <div class="here"><b>"For this casualty"</b>{here.into_iter().map(|l| view! { <p>{l}</p> }).collect_view()}</div> })}
                        {match turn.plain {
                            Plain::Here(w) => view! { <div class="plain"><small>"In plain words, by the AI on this phone. It can leave things out: go by the guideline."</small><p>{w}</p></div> }.into_any(),
                            Plain::Coming => view! { <small role="status">"Putting it in plain words"</small> }.into_any(),
                            Plain::None => ().into_any(),
                        }}
                        {(!more.is_empty()).then(|| view! { <div class="also">{more.into_iter().map(|q| { let t = q.title.clone(); view! { <button on:click=open(q)>{t}</button> } }).collect_view()}</div> })}
                    </div>
                }.into_any()
            }
            Some(t) if t.from == "pick" => view! {
                <div class="told which">{looking(t.can_ask)}<p>{t.text}</p>{t.passages.into_iter().enumerate().map(|(n, q)| view! { <button on:click=move |_| choose(a, place, n)><i>{n + 1}</i><span>{q.title}</span></button> }).collect_view()}</div>
            }.into_any(),
            Some(t) => view! {
                <div class=format!("told {}", t.from)>
                    {looking(t.can_ask)}
                    {t.text.lines().map(|l| match l.split_once(": ").filter(|x| t.from == "record" && x.0.len() < 14) { Some((k, v)) => view! { <p><b>{k.to_string()}</b>" "{v.to_string()}</p> }.into_any(), None => view! { <p>{l.to_string()}</p> }.into_any() }).collect_view()}
                    {(t.from == "record").then(|| view! { <small>"From this card"</small> })}
                    {(t.from == "care").then(|| view! { <button class="cite" on:click=move |_| a.sheet.set(Some(Sheet::Next))><b>"Show the steps"</b><span>"From this card and the TCCC guidelines. Training use only."</span></button> })}
                    {(!t.passages.is_empty()).then(|| view! { <div class="also">{t.passages.into_iter().map(|q| { let t = q.title.clone(); view! { <button on:click=open(q)>{t}</button> } }).collect_view()}</div> })}
                </div>
            }.into_any(),
        }}
    }
}

/// Shown while the AI works on a question that search could not settle.
fn looking(on: bool) -> impl IntoView {
    on.then(|| view! { <p class="closer" role="status">"Looking closer"</p> })
}

#[component]
fn Thread() -> impl IntoView {
    let a = app();
    let typed = RwSignal::new(String::new());
    let end = NodeRef::<leptos::html::Div>::new();
    let begun = Memo::new(move |_| { let w = state(a, true); (w.started, w.trail.len(), w.now.map(|p| p.title)) });
    // What was asked before the app was last closed comes from the record.
    let old = move || {
        let cur = a.cur.get();
        let shown = a.chat.turns.with(|t| t.iter().filter(|t| Some(&t.0) == cur.as_ref() && t.1.told.as_ref().is_some_and(|t| t.from != "pick")).count());
        let mut v: Vec<(String, String, String)> = a.recs.with(|r| r.iter().find(|r| Some(&r.id) == cur.as_ref()).map(|r| r.events.iter().filter_map(|e| match &e.body { Body::Chat { ask, answer, cite } => Some((ask.clone(), answer.clone(), cite.clone())), _ => None }).collect()).unwrap_or_default());
        v.truncate(v.len().saturating_sub(shown));
        v.split_off(v.len().saturating_sub(12))
    };
    let mine = move || { let cur = a.cur.get(); a.chat.turns.with(|t| t.iter().enumerate().filter(|(_, t)| Some(&t.0) == cur.as_ref()).map(|(n, t)| (n, t.1.clone())).collect::<Vec<_>>()) };
    let blank = Memo::new(move |_| mine().is_empty() && old().is_empty());
    // Not on an empty screen: moving it would take a button from under the finger.
    Effect::new(move |_| {
        a.chat.turns.track();
        if blank.get_untracked() { return }
        spawn_local(async move { sleep(60).await; if let Some(e) = end.try_get_untracked().flatten() { e.scroll_into_view() } });
    });
    let send = move || { let t = typed.get_untracked(); if !t.trim().is_empty() { typed.set(String::new()); heard(a, &t, Method::Tap) } };
    view! {
        <div class="thread">
            <button class="walk-go" on:click=move |_| begin(a, false)>
                {icon("walk")}
                <span><b>{move || if begun.get().0 { "Carry on the walk" } else { "Walk me through" }}</b>
                <small>{move || match begun.get() { (true, _, Some(t)) => format!("Next: {t}"), _ => "Step by step, out loud. It fills in the card.".into() }}</small></span>
            </button>
            <p class="hint trial">"Training use only. No clinician has approved these steps yet."</p>
            {move || (begun.get().0).then(|| view! { <button class="link again" on:click=move |_| begin(a, true)>"Start again from the first step"</button> })}
            {move || blank.get().then(|| view! {
                <div class="tries"><p>"Or ask about this casualty, or about TCCC"</p>
                    {["What do I do next?", "How are they doing?", "What has been done so far?", "When can a tourniquet come off?", "How do I seal a chest wound?"].map(|q| view! { <button on:click=move |_| heard(a, q, Method::Tap)>{q}</button> })}
                </div>
            })}
            {move || old().into_iter().map(|(ask, answer, cite)| view! { <Bubble turn=Turn { ask, told: Some(Told { from: if cite.is_empty() { "record".into() } else { "old".into() }, text: if cite.is_empty() { answer } else { format!("{answer}\nTCCC {cite}") }, ..Default::default() }), plain: Plain::None }/> }).collect_view()}
            {move || mine().into_iter().map(|(n, t)| view! { <Bubble turn=t place=n/> }).collect_view()}
            <div node_ref=end></div>
        </div>
        <div class="asking">
            <input type="text" aria-label="Ask about this casualty or TCCC" placeholder="Ask a question" enterkeyhint="send" autocomplete="off" prop:value=move || typed.get() on:input=move |e| typed.set(event_target_value(&e)) on:keydown=move |e| if e.key() == "Enter" { send() }/>
            <button class="send" aria-label="Ask" disabled=move || typed.with(|t| t.trim().is_empty()) on:click=move |_| send()>{icon("send")}</button>
        </div>
    }
}

#[component]
fn WalkView() -> impl IntoView {
    let a = app();
    let walk = Memo::new(move |_| state(a, true));
    let prompt = Memo::new(move |_| walk.with(|w| w.now.clone()));
    // A question in the middle of the walk shows its answer here until it is put away.
    let since = a.chat.turns.with_untracked(Vec::len);
    let aside = RwSignal::new(since);
    let latest = move || a.chat.turns.with(|t| (t.len() > aside.get()).then(|| t.last().map(|x| (t.len() - 1, x.1.clone()))).flatten());
    Effect::new(move |old: Option<Option<String>>| {
        let p = prompt.get();
        let id = p.as_ref().map(|p| p.id.clone());
        if old.flatten() != id {
            aside.set(a.chat.turns.with_untracked(Vec::len));
            if let Some(p) = p {
                // A spoken answer is read back, so a mistake is heard at once.
                let heard = a.chat.note.get_untracked();
                let heard = heard.strip_prefix("I heard: ").map(|h| format!("{h}. ")).unwrap_or_default();
                say(a, format!("{heard}{}", p.speech()));
            }
        }
        id
    });
    let top = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| { prompt.track(); aside.track(); if let Some(t) = top.get() { t.set_scroll_top(0) } });
    let waiting = move || a.card.with(|c| c.unconfirmed);
    view! {
        <div class="walk" node_ref=top>
            <ol class="steps" aria-hidden="true">{Step::ALL.map(|s| view! { <li class:on=move || prompt.with(|p| p.as_ref().and_then(|p| p.step) == Some(s)) class:past=move || prompt.with(|p| p.as_ref().is_some_and(|p| p.step.map_or(p.id.starts_with('z') || p.id.starts_with('n'), |n| n > s)))>{s.letter()}</li> })}</ol>
            <p class="walk-note" role="status">{move || a.chat.note.get()}</p>
            {move || { let g = a.chat.guess.get().filter(|g| prompt.with(|p| p.as_ref().is_some_and(|p| p.id == g.0))); g.map(|(_, key, label)| view! { <div class="guess" role="alert"><b>{format!("Did you mean: {label}?")}</b><button class="yes" on:click=move |_| if let Some(p) = prompt.get_untracked() { answer(a, &p, &key, Method::Voice) }>"Yes"</button><button on:click=move |_| a.chat.guess.set(None)>"No"</button></div> }) }}
            {move || latest().map(|(n, t)| view! { <div class="aside"><Bubble turn=t place=n/><button class="confirm" on:click=move |_| { aside.set(a.chat.turns.with_untracked(Vec::len)); if let Some(p) = prompt.get_untracked() { say(a, p.speech()) } }>"Back to the steps"</button></div> })}
            {move || latest().is_none().then(|| prompt.get()).flatten().map(|p| view! { <StepCard p=p waiting=waiting()/> })}
            <div class="walk-foot">
                <button disabled=move || walk.with(|w| w.trail.is_empty()) on:click=move |_| back(a)>"Back"</button>
                <button on:click=move |_| if let Some(p) = prompt.get_untracked() { speak(a, p.speech(), true) }>"Say again"</button>
                <button on:click=move |_| leave(a)>"Stop"</button>
            </div>
        </div>
    }
}

#[component]
fn StepCard(p: Prompt, waiting: usize) -> impl IntoView {
    let a = app();
    let p = StoredValue::new(p);
    let (kind, n, number, hold) = p.with_value(|p| (p.kind, p.choices.len(), p.number, p.timer));
    let pick = move |k: String| p.with_value(|p| answer(a, p, &k, Method::Tap));
    let cite = p.with_value(|p| p.cite);
    let label = p.with_value(|p| match (p.kind, p.step) { (Kind::Medic, _) => "Get help".to_string(), (_, Some(s)) => s.label().into(), _ => if p.id.starts_with('z') || p.id.starts_with('n') { "Ready to move".into() } else { "First".into() } });
    view! {
        <section class="step" class:fit={number.is_none() && n <= 4} class:do_=kind == Kind::Do class:medic=kind == Kind::Medic class:done=kind == Kind::End>
            <button class="step-top" on:click=move |_| spawn_local(async move { if let Ok(q) = call::<Vec<Quote>>("chat_cited", json!({"cite": cite})).await { a.sheet.set(Some(Sheet::Guide(q))) } })><span>{label}</span><small>{format!("TCCC {cite}")}</small></button>
            <h2>{p.with_value(|p| p.title.clone())}</h2>
            {p.with_value(|p| (!p.more.is_empty()).then(|| view! { <p class="more">{p.more.clone()}</p> }))}
            {hold.map(|s| view! { <Hold secs=s/> })}
            {(kind == Kind::End && waiting > 0).then(|| view! { <button class="wide" on:click=move |_| a.mode.set(Mode::Talk)>{format!("{waiting} spoken entries to confirm")}</button> })}
        </section>
        {number.map(|k| view! { <Numbers kind=k pick=Callback::new(pick)/> })}
        <div class="answers" class:beside=number.is_some() class:many={n > 4} class:two={n == 2 || n == 3 || n == 4}>
            {p.with_value(|p| p.choices.clone()).into_iter().map(|c| { let k = c.key.clone(); let main = matches!(c.key.as_str(), "done" | "next" | "again"); view! { <button class:main=main class:quiet=matches!(c.key.as_str(), "cant" | "unsure") on:click=move |_| pick(k.clone())>{c.label}</button> } }).collect_view()}
        </div>
    }
}

/// Counts down a hold, such as three minutes of pressure.
#[component]
fn Hold(secs: u32) -> impl IntoView {
    let a = app();
    let from = RwSignal::new(now_ms());
    let left = RwSignal::new(secs as i64);
    let alive = StoredValue::new(true);
    on_cleanup(move || alive.set_value(false));
    spawn_local(async move {
        let mut told = false;
        while alive.try_get_value() == Some(true) {
            let l = (secs as i64 - (now_ms() - from.get_untracked()) / 1000).max(0);
            if l > 0 { told = false }
            if left.get_untracked() != l { left.set(l) }
            if l == 0 && !told {
                told = true;
                native::buzz(120);
                if secs > 30 { say(a, "Time is up. Check it.".into()) }
            }
            sleep(200).await;
        }
    });
    view! { <button class="hold" class:up=move || left.get() == 0 aria-label="Start the time again" on:click=move |_| { from.set(now_ms()); native::buzz(20) }><b>{move || { let l = left.get(); format!("{}:{:02}", l / 60, l % 60) }}</b><small>{move || if left.get() == 0 { "Time is up" } else { "Hold. Tap to start over" }}</small></button> }
}

#[component]
fn Numbers(kind: Number, pick: Callback<String>) -> impl IntoView {
    let typed = RwSignal::new(String::new());
    if kind == Number::Pain {
        return view! { <div class="pain">{(0..=10).map(|n| view! { <button on:click=move |_| pick.run(n.to_string())>{n}</button> }).collect_view()}</div> }.into_any();
    }
    let (lo, hi) = kind.range();
    let ok = move || typed.with(|t| t.parse::<u16>().is_ok_and(|n| (lo..=hi).contains(&n)));
    view! {
        <div class="digits"><div class="keys">{(1..=9).chain([0]).map(|n| view! { <button on:click=move |_| typed.update(|t| if t.len() < 3 { t.push_str(&n.to_string()) })>{n}</button> }).collect_view()}
            <button class="fn" on:click=move |_| typed.update(|t| { t.pop(); })>"Delete"</button><output aria-live="polite">{move || typed.get()}</output><button class="fn save" disabled=move || !ok() on:click=move |_| pick.run(typed.get_untracked())>"Save"</button></div></div>
    }.into_any()
}

/// The guideline's own words.
#[component]
pub fn Guide(quotes: Vec<Quote>) -> impl IntoView {
    view! {
        {quotes.into_iter().map(|q| view! { <article class="passage"><h3>{q.title}</h3><small>{format!("TCCC Guidelines, 01 May 2026. {}", q.cite)}</small>{q.text.lines().map(|l| view! { <p class=if l.starts_with(['•', '−', '-', '§']) || l.chars().next().is_some_and(|c| c.is_ascii_digit()) { "in" } else { "" }>{l.to_string()}</p> }).collect_view()}</article> }).collect_view()}
    }
}

#[component]
pub fn VoiceSheet() -> impl IntoView {
    let a = app();
    let how = move |k: &'static str, t: &'static str, s: &'static str| view! {
        <button class="choice" class:on=move || a.prefs.with(|p| p.listen == k) aria-pressed=move || a.prefs.with(|p| p.listen == k).to_string() on:click=move |_| { hush(a); a.set_prefs(|p| p.listen = k.into()); native::buzz(20); a.sheet.set(None) }><b>{t}</b><small>{s}</small></button>
    };
    view! {
        <div class="choices">
            {how("button", "With the microphone button", "Hold it, talk, let go.")}
            {how("free", "Hands-free", "It listens after each step. Just answer.")}
            {how("wake", "When I say \u{201c}Hey TacCare\u{201d}", "It goes to sleep when nobody talks, and wakes when you say its name.")}
        </div>
        <p class="hint">"It listens only while Chat is open on a casualty. Sound is turned into words on this phone and is never kept. Hands-free uses more battery."</p>
        {crate::mark("Read steps and answers aloud", move || if a.prefs.with(|p| p.speak) { "on" } else { "" }, move || { let on = !a.prefs.with_untracked(|p| p.speak); if !on { hush(a) } a.set_prefs(|p| p.speak = on) })}
    }
}

/// The microphone button, while Chat is open.
pub fn from_button(a: App, t: Said) {
    if t.sure || woken(&t.text).is_some() {
        let words = woken(&t.text).filter(|r| !r.is_empty()).unwrap_or(t.text);
        heard(a, &words, Method::Voice);
    } else {
        a.chat.note.set("Not clear. Say it again, closer to the phone.".into());
        a.toast.set(Some(Toast { text: "Not clear. Say it again, closer to the phone.".into(), ids: vec![], until: now_ms() + 5000, ask_avpu: false }));
    }
}
