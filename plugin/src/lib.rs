//! The phone's own abilities: hardware keys, biometrics, text and barcode recognition,
//! sharing, haptics, memory pressure. Desktop builds get harmless stand-ins.
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use taccare_core::api::Seen;
use tauri::{plugin::TauriPlugin, AppHandle, Manager, Runtime};

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_taccare);

pub struct Phone<R: Runtime> {
    #[cfg(mobile)]
    handle: tauri::plugin::PluginHandle<R>,
    #[cfg(desktop)]
    _app: AppHandle<R>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    /// The user closed the prompt, or too many misses. The PIN still works.
    Cancelled,
    /// A new face or finger was added. Biometrics must be set up again.
    Changed,
    Unavailable,
    Other(String),
}

#[derive(Deserialize)]
struct Data {
    data: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Info {
    pub ram_mb: u32,
    /// "ready", "none", "weak", "denied", "busy" or "no"
    pub bio: String,
    pub wifi: bool,
    pub online: bool,
    /// 0 to 1, or negative when unknown.
    pub battery: f32,
    pub charging: bool,
    pub hot: bool,
    pub free_mb: u32,
    pub model: String,
}

impl<R: Runtime> Phone<R> {
    #[cfg(mobile)]
    fn call<T: DeserializeOwned>(&self, cmd: &str, args: Value) -> Result<T, Fail> {
        use tauri::plugin::mobile::PluginInvokeError as E;
        self.handle.run_mobile_plugin(cmd, args).map_err(|e| match e {
            E::InvokeRejected(r) => match r.code.as_deref() {
                Some("cancelled") => Fail::Cancelled,
                Some("changed") => Fail::Changed,
                Some("unavailable") => Fail::Unavailable,
                _ => Fail::Other(r.message.unwrap_or_else(|| "The phone refused that.".into())),
            },
            _ => Fail::Other("The phone did not answer.".into()),
        })
    }
    #[cfg(desktop)]
    fn call<T: DeserializeOwned>(&self, _cmd: &str, _args: Value) -> Result<T, Fail> {
        Err(Fail::Unavailable)
    }

    fn bytes(&self, cmd: &str, data: &[u8]) -> Result<Vec<u8>, Fail> {
        use base64::{engine::general_purpose::STANDARD as B, Engine};
        let d: Data = self.call(cmd, json!({"data": B.encode(data)}))?;
        B.decode(d.data).map_err(|_| Fail::Other("Bad answer from the phone.".into()))
    }
    pub fn device_seal(&self, d: &[u8]) -> Result<Vec<u8>, Fail> {
        self.bytes("deviceSeal", d)
    }
    pub fn device_open(&self, d: &[u8]) -> Result<Vec<u8>, Fail> {
        self.bytes("deviceOpen", d)
    }
    pub fn bio_seal(&self, d: &[u8]) -> Result<Vec<u8>, Fail> {
        self.bytes("bioSeal", d)
    }
    /// Shows the face or fingerprint prompt. Blocks until answered: never call on the
    /// main thread.
    pub fn bio_enroll(&self) -> Result<(), Fail> {
        self.call::<Value>("bioEnroll", json!({})).map(|_| ())
    }
    pub fn bio_open(&self, d: &[u8]) -> Result<Vec<u8>, Fail> {
        self.bytes("bioOpen", d)
    }
    pub fn destroy_keys(&self) {
        let _ = self.call::<Value>("destroyKeys", json!({}));
    }
    pub fn info(&self) -> Info {
        self.call("info", json!({})).unwrap_or(Info { ram_mb: 8192, online: true, wifi: true, battery: -1.0, free_mb: 10_000, ..Default::default() })
    }
    pub fn recognize(&self, jpeg_b64: &str, codes_only: bool) -> Result<Seen, Fail> {
        self.call("recognize", json!({"jpeg": jpeg_b64, "codes": codes_only}))
    }
    /// Recognized text on each page of a PDF, pages stacked top to bottom.
    pub fn read_pdf(&self, pdf_b64: &str) -> Result<Seen, Fail> {
        self.call("readPdf", json!({"pdf": pdf_b64}))
    }
    pub fn share(&self, name: &str, mime: &str, data_b64: &str) -> Result<(), Fail> {
        self.call::<Value>("share", json!({"name": name, "mime": mime, "data": data_b64})).map(|_| ())
    }
    pub fn secure_screen(&self, on: bool) {
        let _ = self.call::<Value>("secureScreen", json!({"on": on}));
    }
    pub fn haptic(&self, ms: u32) {
        let _ = self.call::<Value>("haptic", json!({"ms": ms}));
    }
    /// Delete anything the web view or the share sheet left behind.
    pub fn clear_web_data(&self) {
        let _ = self.call::<Value>("clearWebData", json!({}));
    }
    pub fn on_low_memory(&self, f: impl Fn() + Send + Sync + 'static) {
        let handler = tauri::ipc::Channel::<Value>::new(move |_| {
            f();
            Ok(())
        });
        let _ = self.call::<Value>("onLowMemory", json!({"handler": handler}));
    }

    // ---- other phones: plain byte pipes, see crates/link for what goes through them ----

    /// "ready", "off", "denied" or "no", and whether NFC is on.
    pub fn link_ready(&self) -> (String, bool) {
        let v = self.call::<Value>("linkReady", json!({})).unwrap_or_default();
        (v["state"].as_str().unwrap_or("no").to_string(), v["nfc"] == true)
    }
    /// Starts listening and announcing. Returns the channel number.
    pub fn link_host(&self, tag: u32, number: u16) -> Result<u16, Fail> {
        self.call::<Value>("linkHost", json!({"tag": format!("{tag:08x}"), "number": format!("{number:04x}")})).map(|v| v["psm"].as_u64().unwrap_or(0) as u16)
    }
    pub fn link_offer(&self, ticket: &str) {
        let _ = self.call::<Value>("linkOffer", json!({"text": ticket}));
    }
    pub fn link_knock(&self, ms: u64) -> Option<i64> {
        self.call::<Value>("linkKnock", json!({"ms": ms})).ok().and_then(|v| v["id"].as_i64()).filter(|i| *i > 0)
    }
    pub fn link_find(&self) -> Result<(), Fail> {
        self.call::<Value>("linkFind", json!({})).map(|_| ())
    }
    /// Beacons nearby as hex, nearest first, and the text of a phone that was just tapped.
    pub fn link_found(&self) -> (Vec<String>, Option<String>) {
        let v = self.call::<Value>("linkFound", json!({})).unwrap_or_default();
        (v["beacons"].as_array().map(|a| a.iter().filter_map(|b| b.as_str().map(String::from)).collect()).unwrap_or_default(), v["ticket"].as_str().filter(|t| !t.is_empty()).map(String::from))
    }
    pub fn link_join(&self, tag: u32) -> Result<i64, Fail> {
        self.call::<Value>("linkJoin", json!({"text": format!("{tag:08x}")})).map(|v| v["id"].as_i64().unwrap_or(0))
    }
    /// Empty when the link is down or nothing came in time.
    pub fn link_read(&self, id: i64, ms: u64) -> Vec<u8> {
        use base64::{engine::general_purpose::STANDARD as B, Engine};
        self.call::<Value>("linkRead", json!({"id": id, "ms": ms})).ok().and_then(|v| B.decode(v["data"].as_str()?).ok()).unwrap_or_default()
    }
    pub fn link_write(&self, id: i64, d: &[u8]) -> Result<(), Fail> {
        use base64::{engine::general_purpose::STANDARD as B, Engine};
        self.call::<Value>("linkWrite", json!({"id": id, "data": B.encode(d)})).map(|_| ())
    }
    pub fn link_close(&self, id: i64) {
        let _ = self.call::<Value>("linkClose", json!({"id": id}));
    }
    pub fn link_stop(&self) {
        let _ = self.call::<Value>("linkStop", json!({}));
    }

    /// Err("permission") means the person has not been asked yet.
    pub fn mic_start(&self) -> Result<(), Fail> {
        self.call::<Value>("micStart", json!({})).map(|_| ())
    }
    pub fn mic_level(&self) -> f64 {
        self.call::<Value>("micLevel", json!({})).ok().and_then(|v| v["level"].as_f64()).unwrap_or(0.0)
    }
    pub fn mic_stop(&self, keep: bool) -> Result<String, Fail> {
        self.call::<Value>("micStop", json!({"keep": keep})).map(|v| v["data"].as_str().unwrap_or("").to_string())
    }
    /// Reads aloud and waits for the end. False when it was stopped or the phone has no voice.
    pub fn speak(&self, text: &str) -> bool {
        self.call::<Value>("speak", json!({"text": text})).ok().and_then(|v| v["done"].as_bool()).unwrap_or(false)
    }
    pub fn hush(&self) {
        let _ = self.call::<Value>("hush", json!({}));
    }
    pub fn vision_load(&self, path: &str) -> Result<(), Fail> {
        self.call::<Value>("visionLoad", json!({"path": path})).map(|_| ())
    }
    pub fn vision_ask(&self, jpeg_b64: &str, prompt: &str) -> Result<String, Fail> {
        #[derive(Deserialize)]
        struct T {
            text: String,
        }
        self.call::<T>("visionAsk", json!({"jpeg": jpeg_b64, "prompt": prompt})).map(|t| t.text)
    }
    pub fn vision_unload(&self) {
        let _ = self.call::<Value>("visionUnload", json!({}));
    }
}

pub trait PhoneExt<R: Runtime> {
    fn phone(&self) -> tauri::State<'_, Phone<R>>;
}
impl<R: Runtime, T: Manager<R>> PhoneExt<R> for T {
    fn phone(&self) -> tauri::State<'_, Phone<R>> {
        self.state::<Phone<R>>()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("taccare")
        .setup(|app, _api| {
            #[cfg(target_os = "android")]
            let phone = Phone { handle: _api.register_android_plugin("com.microhealth.taccare.plugin", "TacCarePlugin")? };
            #[cfg(target_os = "ios")]
            let phone = Phone { handle: _api.register_ios_plugin(init_plugin_taccare)? };
            #[cfg(desktop)]
            let phone = Phone { _app: app.clone() };
            app.manage(phone);
            Ok(())
        })
        .build()
}
