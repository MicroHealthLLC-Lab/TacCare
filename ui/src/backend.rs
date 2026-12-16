//! Calls into the app shell. In a plain browser the same calls are answered from memory,
//! so every screen can be run and tested without a phone.
use crate::native;
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use taccare_core::api::*;
use taccare_core::*;

pub async fn call<T: DeserializeOwned>(cmd: &str, args: Value) -> Result<T, String> {
    let v = if native::has_tauri() {
        let a = args.serialize(&serde_wasm_bindgen::Serializer::json_compatible()).map_err(|e| e.to_string())?;
        let r = native::invoke(cmd, a).await.map_err(|e| e.as_string().unwrap_or_else(|| "TacCare could not do that.".into()))?;
        return serde_wasm_bindgen::from_value(r).map_err(|e| e.to_string());
    } else {
        if cmd == "speak" {
            crate::app::sleep(900).await;
        }
        demo(cmd, args)?
    };
    serde_json::from_value(v).map_err(|e| e.to_string())
}

#[derive(Default)]
struct Demo {
    pin: Option<String>,
    open: bool,
    recs: Vec<Rec>,
    since_lock: Vec<String>,
    secrets: HashMap<String, Value>,
    prefs: Prefs,
    photos: HashMap<String, String>,
}
thread_local!(static DEMO: RefCell<Demo> = RefCell::new(Demo::default()));

fn demo(cmd: &str, a: Value) -> Result<Value, String> {
    DEMO.with_borrow_mut(|d| {
        let s = |k: &str| a[k].as_str().unwrap_or_default().to_string();
        Ok(match cmd {
            "boot" => json!(Boot { state: if d.pin.is_none() { "setup" } else if d.open { "open" } else { "locked" }.into(), device: "browser".into(), prefs: d.prefs.clone(), bio_state: "none".into(), platform: "browser".into(), ram_mb: 8192 }),
            "setup" => {
                d.pin = Some(s("pin"));
                d.open = true;
                d.secrets.insert("profile".into(), a["profile"].clone());
                Value::Null
            }
            "unlock" => {
                if d.pin.as_deref() == Some(&s("pin")) {
                    d.open = true;
                    json!("Open")
                } else {
                    json!({"Wrong": {"left": 4}})
                }
            }
            // The real guideline search needs the phone. The preview shows one passage.
            "chat_find" => {
                let quote = |cite: &str, title: &str, lead: &str, text: &str| taccare_core::api::Quote { cite: cite.into(), title: title.into(), lead: lead.into(), text: text.into() };
                let q = s("question").to_lowercase();
                if q.contains("tourniquet") || q.contains("chest") {
                    let (c, t, l) = if q.contains("chest") { ("Tactical Field Care 5b", "Chest seal for a sucking chest wound", "b. All open and/or sucking chest wounds should be treated by immediately applying a vented chest seal to cover the defect.") } else { ("Tactical Field Care 6a(3)", "Taking a tourniquet off (conversion)", "Every effort should be made to convert tourniquets in less than 2 hours if bleeding can be controlled with other means.") };
                    json!(taccare_core::api::Told { from: "guide".into(), passages: vec![quote(c, t, l, l), quote("Tactical Field Care 6a(2)", "Check the tourniquet again", "2. Reassess prior tourniquet application.", "2. Reassess prior tourniquet application.")], ..Default::default() })
                } else if q.contains("pack") {
                    json!(taccare_core::api::Told { from: "pick".into(), text: "Which of these do you mean?".into(), passages: vec![quote("Tactical Field Care 8e", "Open skull wound", "DO NOT pack any material into the wound cavity.", "DO NOT pack any material into the wound cavity."), quote("Tactical Field Care 3b", "Packing a wound; junctional tourniquets", "Hemostatic dressings should be applied with at least 3 minutes of direct pressure.", "Hemostatic dressings should be applied with at least 3 minutes of direct pressure.")], ..Default::default() })
                } else {
                    json!(taccare_core::api::Told { from: "no".into(), text: taccare_core::ask::NOT_THERE.into(), ..Default::default() })
                }
            }
            "chat_cited" => json!([taccare_core::api::Quote { cite: s("cite"), title: "Guideline passage".into(), lead: String::new(), text: "The full text is shown in the phone app.".into() }]),
            "speak" => json!(true),
            "hush" => Value::Null,
            "bio_state" => json!("none"),
            "give_start" | "take_start" | "take_join" | "link_stop" => Value::Null,
            "give_state" => json!(taccare_core::api::Giving { state: "ready".into(), name: "Phone 27".into(), code: "481902".into(), ticket: "TC2/q83vASNFZ4k/AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8".into(), nfc: true, ..Default::default() }),
            "take_state" => json!(taccare_core::api::Taking { state: "ready".into(), nfc: true, near: vec![(7, "Phone 27".into())], ..Default::default() }),
            "bio_enroll" => return Err("Adding a fingerprint needs the phone app.".into()),
            "lock" => {
                d.open = false;
                d.since_lock.clear();
                Value::Null
            }
            "casualties" => json!(d.recs.iter().filter(|r| d.open || d.since_lock.contains(&r.id)).collect::<Vec<_>>()),
            "new_casualty" => {
                let n = d.recs.iter().map(|r| r.number).max().unwrap_or(0) + 1;
                let id = uuid::Uuid::new_v4().to_string();
                let now = js_sys::Date::now() as i64;
                let author: Author = serde_json::from_value(a["author"].clone()).unwrap_or_default();
                let e = Event { id: uuid::Uuid::new_v4().to_string(), casualty: id.clone(), at: now, recorded: now, author, device: "browser".into(), method: Method::Tap, confirmed: true, check: None, body: Body::Created { number: n } };
                let r = Rec { id: id.clone(), number: n, events: vec![e] };
                d.since_lock.push(id);
                d.recs.push(r.clone());
                json!(r)
            }
            "append" => {
                let ev: Vec<Event> = serde_json::from_value(a["events"].clone()).map_err(|e| e.to_string())?;
                for e in ev {
                    if let Some(r) = d.recs.iter_mut().find(|r| r.id == e.casualty) {
                        r.events.push(e);
                    }
                }
                Value::Null
            }
            "merge" => {
                let ev: Vec<Event> = serde_json::from_value(a["events"].clone()).map_err(|e| e.to_string())?;
                let id = ev.first().map(|e| e.casualty.clone()).ok_or("Nothing to add.")?;
                if !d.recs.iter().any(|r| r.id == id) {
                    let n = d.recs.iter().map(|r| r.number).max().unwrap_or(0) + 1;
                    d.recs.push(Rec { id: id.clone(), number: n, events: vec![] });
                }
                let r = d.recs.iter_mut().find(|r| r.id == id).unwrap();
                for e in ev {
                    if !r.events.iter().any(|x| x.id == e.id) {
                        r.events.push(e);
                    }
                }
                json!(r)
            }
            "secret_get" => d.secrets.get(&s("k")).cloned().unwrap_or(Value::Null),
            "secret_put" => {
                d.secrets.insert(s("k"), a["v"].clone());
                Value::Null
            }
            "prefs_put" => {
                d.prefs = serde_json::from_value(a["prefs"].clone()).unwrap_or_default();
                Value::Null
            }
            "wipe" => {
                *d = Demo::default();
                Value::Null
            }
            "photo_add" => {
                d.photos.insert(s("id"), s("jpeg"));
                Value::Null
            }
            "photo_get" => json!(d.photos.get(&s("id")).cloned().ok_or("That photo is not on this phone.")?),
            "stubs" => json!([{"id": "demo", "number": 99, "created": crate::now_ms() - 86_400_000 * 9}]),
            "restore" => return Err("Bringing a casualty back needs the phone app.".into()),
            "people_search" => json!([Identity { last: Some("TEST-SERVER".into()), first: Some("RILEY".into()), dod_id: Some("9999900077".into()), allergies: Some("Penicillin".into()), ..Default::default() }]),
            "usage" => json!({"total": 1_250_000, "photos": 1_100_000, "unsynced_entries": d.recs.iter().map(|r| r.events.len()).sum::<usize>(), "unsynced_photos": d.photos.len(), "oldest_unsynced": null, "offloaded": 0}),
            "offload_now" => json!(0),
            "models" => json!(Models { note: "Models run only on a phone.".into(), ..Default::default() }),
            "sync_now" | "sync_test" => json!(SyncReport { message: "Sync needs the phone app.".into(), ..Default::default() }),
            "transcribe" => json!({"text": "Gunshot wound right thigh, tourniquet right leg fourteen thirty-two, ketamine fifty IN, pulse one-twenty, he's responding to voice", "sure": true}),
            "recognize" => json!(Seen::default()),
            "change_pin" => {
                d.pin = Some(s("pin"));
                Value::Null
            }
            _ => Value::Null,
        })
    })
}
