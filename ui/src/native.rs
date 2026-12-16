use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/native.js")]
extern "C" {
    pub fn tz_offset() -> i32;
    pub fn has_tauri() -> bool;
    #[wasm_bindgen(catch)]
    pub async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
    pub async fn listen(name: &str, f: &js_sys::Function);
    pub fn buzz(ms: u32);
    pub async fn keep_awake(on: bool);
    #[wasm_bindgen(catch)]
    pub async fn cam_start(video: &web_sys::HtmlVideoElement) -> Result<(), JsValue>;
    pub fn cam_stop();
    pub async fn cam_torch(on: bool);
    pub fn cam_crop(video: &web_sys::HtmlVideoElement, frame: &web_sys::Element, max: u32, q: f64) -> String;
    pub fn cam_shot(video: &web_sys::HtmlVideoElement, max: u32, q: f64) -> String;
    #[wasm_bindgen(catch)]
    pub async fn shrink(b64: &str, mime: &str, max: u32, q: f64) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    pub async fn file_b64(file: &web_sys::File) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    pub async fn mic_start(level: &js_sys::Function) -> Result<(), JsValue>;
    pub fn mic_cancel() -> JsValue;
    #[wasm_bindgen(catch)]
    pub async fn mic_stop() -> Result<JsValue, JsValue>;
    pub fn save_file(name: &str, mime: &str, b64: &str);
    pub fn set_theme(t: &str);
}
