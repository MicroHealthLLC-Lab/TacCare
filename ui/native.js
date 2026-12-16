// The few things the screen needs from the browser engine itself.
let stream = null, audio = null;

export function tz_offset() { return -new Date().getTimezoneOffset(); }

export async function invoke(cmd, args) {
  return await window.__TAURI__.core.invoke(cmd, args);
}
export function has_tauri() { return !!(window.__TAURI__ && window.__TAURI__.core); }
export async function listen(name, f) {
  if (window.__TAURI__ && window.__TAURI__.event) await window.__TAURI__.event.listen(name, e => f(e.payload));
}
export function buzz(ms) {
  if (has_tauri()) window.__TAURI__.core.invoke("haptic", { ms }).catch(() => {});
  else if (navigator.vibrate) navigator.vibrate(ms);
}

let wake = null;
export async function keep_awake(on) {
  try {
    if (on && !wake && navigator.wakeLock) { wake = await navigator.wakeLock.request("screen"); wake.addEventListener("release", () => { wake = null; }); }
    else if (!on && wake) { await wake.release(); wake = null; }
  } catch (_) {}
}

export async function cam_start(video) {
  cam_stop();
  stream = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: { ideal: "environment" }, width: { ideal: 1920 }, height: { ideal: 1080 } } });
  video.srcObject = stream;
  await video.play();
}
export function cam_stop() {
  if (stream) stream.getTracks().forEach(t => t.stop());
  stream = null;
}
export async function cam_torch(on) {
  const t = stream && stream.getVideoTracks()[0];
  if (t) { try { await t.applyConstraints({ advanced: [{ torch: on }] }); } catch (_) {} }
}
function draw(src, w, h, max, q) {
  const k = Math.min(1, max / Math.max(w, h));
  const c = document.createElement("canvas");
  c.width = Math.round(w * k); c.height = Math.round(h * k);
  c.getContext("2d").drawImage(src, 0, 0, c.width, c.height);
  // Re-encoding through a canvas also drops location and other metadata.
  return c.toDataURL("image/jpeg", q).split(",")[1];
}
export function cam_shot(video, max, q) { return draw(video, video.videoWidth, video.videoHeight, max, q); }
// Only what is inside the frame on screen, with a little room around it, at full sharpness.
export function cam_crop(video, frame, max, q) {
  const v = video.getBoundingClientRect(), f = frame.getBoundingClientRect(), vw = video.videoWidth, vh = video.videoHeight;
  const k = Math.max(v.width / vw, v.height / vh), room = 0.06;
  const at = (a, b, n) => Math.max(0, Math.min(n, (a - b) / k));
  const ox = v.left + (v.width - vw * k) / 2, oy = v.top + (v.height - vh * k) / 2;
  const x0 = at(f.left - f.width * room, ox, vw), x1 = at(f.right + f.width * room, ox, vw), y0 = at(f.top - f.height * room, oy, vh), y1 = at(f.bottom + f.height * room, oy, vh);
  const w = x1 - x0, h = y1 - y0, z = Math.min(1, max / Math.max(w, h)), c = document.createElement("canvas");
  if (!(w > 0 && h > 0)) return cam_shot(video, max, q);
  c.width = Math.round(w * z); c.height = Math.round(h * z);
  c.getContext("2d").drawImage(video, x0, y0, w, h, 0, 0, c.width, c.height);
  return c.toDataURL("image/jpeg", q).split(",")[1];
}
export async function shrink(b64, mime, max, q) {
  const img = new Image();
  img.src = `data:${mime};base64,${b64}`;
  await img.decode();
  return draw(img, img.naturalWidth, img.naturalHeight, max, q);
}

export async function file_b64(file) {
  const b = new Uint8Array(await file.arrayBuffer());
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
  return btoa(s);
}

// On Android the phone records (see Ear.kt); here we only ask for leave and watch the level.
let native = null, loud = 0, top = 0;
// When sound was last near the level of this speaker's voice.
function hear(l) { top = Math.max(top * 0.995, l); if (l > Math.max(0.01, top * 0.12)) loud = Date.now(); }
async function mic_native(level) {
  if (!window.__TAURI__ || !/Android/.test(navigator.userAgent)) return false;
  try { await window.__TAURI__.core.invoke("mic_start"); } catch (_) {
    (await navigator.mediaDevices.getUserMedia({ audio: true })).getTracks().forEach(t => t.stop());
    await window.__TAURI__.core.invoke("mic_start");
  }
  native = setInterval(async () => { const l = await window.__TAURI__.core.invoke("mic_level"); if (native) { hear(l); level(l); } }, 80);
  return true;
}
export async function mic_start(level) {
  mic_cancel();
  loud = top = 0;
  if (await mic_native(level)) return;
  const s = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: false, noiseSuppression: false, autoGainControl: true } });
  const ctx = new AudioContext({ sampleRate: 16000 });
  const me = { s, ctx, parts: [], n: 0 };
  audio = me;
  const src = ctx.createMediaStreamSource(s);
  const take = f => {
    me.parts.push(f); me.n += f.length;
    let p = 0; for (let i = 0; i < f.length; i += 4) p = Math.max(p, Math.abs(f[i]));
    hear(p); if (me.parts.length % 8 === 0) level(p);
  };
  try {
    await ctx.audioWorklet.addModule("/tap.js");
    const node = new AudioWorkletNode(ctx, "tap");
    node.port.onmessage = e => take(e.data);
    src.connect(node);
  } catch (_) {
    const node = ctx.createScriptProcessor(2048, 1, 1);
    node.onaudioprocess = e => take(new Float32Array(e.inputBuffer.getChannelData(0)));
    src.connect(node); node.connect(ctx.destination);
  }
}
export function mic_cancel() {
  if (native) { clearInterval(native); native = null; window.__TAURI__.core.invoke("mic_stop", { keep: false }); }
  if (!audio) return null;
  const a = audio; audio = null;
  a.s.getTracks().forEach(t => t.stop());
  a.ctx.close();
  return a;
}
// 16-bit mono PCM at 16 kHz, base64.
export async function mic_stop() {
  // Thumbs lift before the last word is out. Wait for the voice to stop, 0.7 s at most.
  for (const t0 = Date.now(); Date.now() - t0 < 180 || (Date.now() - loud < 250 && Date.now() - t0 < 700);) await new Promise(r => setTimeout(r, 40));
  if (native) { clearInterval(native); native = null; return window.__TAURI__.core.invoke("mic_stop", { keep: true }); }
  const a = mic_cancel();
  if (!a) return "";
  const rate = a.ctx.sampleRate || 16000, all = new Float32Array(a.n);
  let o = 0; for (const p of a.parts) { all.set(p, o); o += p.length; }
  const n = Math.floor(all.length * 16000 / rate), out = new Int16Array(n);
  for (let i = 0; i < n; i++) { const v = all[Math.floor(i * rate / 16000)]; out[i] = Math.max(-1, Math.min(1, v)) * 32767; }
  const b = new Uint8Array(out.buffer); let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
  return btoa(s);
}

export function save_file(name, mime, b64) {
  const a = document.createElement("a");
  a.href = `data:${mime};base64,${b64}`; a.download = name; a.click();
}
// "auto" follows the phone, and changes with it.
const dark = matchMedia("(prefers-color-scheme: dark)"); let theme = "auto";
const paint = () => { document.documentElement.dataset.theme = theme === "auto" ? (dark.matches ? "night" : "day") : theme; };
dark.addEventListener("change", paint); paint();
export function set_theme(t) { theme = t; paint(); }
