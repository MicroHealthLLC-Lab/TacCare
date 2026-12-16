//! Types shared by the app shell and the screen code.
use crate::model::*;
use crate::roster::Person;
use serde::{Deserialize, Serialize};

/// Readable while locked, so nothing here may describe a person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub theme: String,
    pub zulu: bool,
    pub lefty: bool,
    /// Under-fire quadrants as seen from the casualty's head.
    pub from_head: bool,
    pub mode: String,
    pub tq_type: String,
    pub relock_min: u32,
    pub limit_mb: u32,
    pub radio_silent: bool,
    pub wifi_only: bool,
    /// Use the AI on this phone, once it is downloaded.
    pub ai: bool,
    pub photo_ai: bool,
    /// Biometrics off until the next PIN.
    pub capture_risk: bool,
    pub bio: bool,
    pub remove_after_days: u32,
    pub block_screenshots: bool,
    /// Chat and Walk me through read aloud.
    pub speak: bool,
    /// "button", "free" (listens after each question) or "wake" ("Hey TacCare").
    pub listen: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { theme: "auto".into(), zulu: false, lefty: false, from_head: false, mode: "card".into(), tq_type: "CAT".into(), relock_min: 15, limit_mb: 2048, radio_silent: false, wifi_only: false, ai: true, photo_ai: true, capture_risk: false, bio: false, remove_after_days: 0, block_screenshots: true, speak: true, listen: "button".into() }
    }
}

/// One answer in Chat.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Told {
    /// "record", "care" (from the card and the written rules), "guide", "pick" (one of these, the person says which), "near" (not covered, but these are close) or "no".
    pub from: String,
    pub text: String,
    pub passages: Vec<Quote>,
    /// The AI on this phone can put it in plainer words.
    pub can_word: bool,
    /// Search was not sure, and the AI on this phone could look.
    pub can_ask: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quote {
    pub cite: String,
    pub title: String,
    /// The line that speaks to the question.
    pub lead: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub last4: String,
    pub role: String,
    pub service: String,
    pub unit: String,
}

impl Profile {
    pub fn author(&self) -> Author {
        let role = crate::content::ROLES.iter().find(|(k, _)| *k == self.role).map_or("Other", |(_, v)| v);
        Author { id: self.id.clone(), name: self.name.clone(), role: role.into(), verified: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RosterSet {
    pub name: String,
    pub loaded: Ms,
    pub expires: Ms,
    pub people: Vec<Person>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Boot {
    /// "setup", "locked" or "open"
    pub state: String,
    pub device: String,
    pub prefs: Prefs,
    /// "ready", "none" (nothing added on the phone), "weak", "denied", "busy" or "no"
    pub bio_state: String,
    pub platform: String,
    pub ram_mb: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rec {
    pub id: String,
    pub number: u32,
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    pub name: String,
    pub url: String,
    /// "none", "token" or "client"
    pub auth: String,
    pub token: String,
    pub client_id: String,
    pub client_secret: String,
    pub token_url: String,
    /// "fhir" or "simplr"
    pub adapter: String,
    pub device_key: String,
    pub device_secret: String,
    pub download: bool,
    /// A certificate authority to trust for this server, as PEM text. Then only that one is trusted.
    pub ca: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncReport {
    pub ok: bool,
    pub message: String,
    pub sent: u32,
    pub photos: u32,
    pub received: u32,
    pub at: Ms,
    pub kept_back: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    pub barcodes: Vec<String>,
    /// Text lines, top to bottom.
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Models {
    pub speech: bool,
    pub vision: bool,
    pub vision_supported: bool,
    pub vision_loaded: bool,
    pub vision_mb: u32,
    pub note: String,
}

/// What dictation heard, and whether it is clear enough to fill a card from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub text: String,
    pub sure: bool,
}

/// The hand-off screen, as the app sees it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Giving {
    /// "starting", "ready", "off", "denied", "no" or "failed"
    pub state: String,
    pub error: Option<String>,
    pub name: String,
    pub code: String,
    pub ticket: String,
    pub nfc: bool,
    pub takers: Vec<Taker>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Taker {
    pub name: String,
    pub words: String,
    pub done: bool,
    pub failed: bool,
}
/// The receive screen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Taking {
    pub state: String,
    pub error: Option<String>,
    pub nfc: bool,
    /// Phones that are handing off nearby: tag and name.
    pub near: Vec<(u32, String)>,
    /// Set while a hand-off runs.
    pub busy: Option<String>,
    /// The casualties received. The first one is opened.
    pub done: Vec<String>,
}
