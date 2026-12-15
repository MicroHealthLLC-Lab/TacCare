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

export async function mic_start(level) {
  mic_cancel();
  const s = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: false, noiseSuppression: true, autoGainControl: true } });
  const ctx = new AudioContext({ sampleRate: 16000 });
  const me = { s, ctx, parts: [], n: 0 };
  audio = me;
  const src = ctx.createMediaStreamSource(s);
  const take = f => {
    me.parts.push(f); me.n += f.length;
    let p = 0; for (let i = 0; i < f.length; i += 4) p = Math.max(p, Math.abs(f[i]));
    if (me.parts.length % 8 === 0) level(p);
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
  if (!audio) return null;
  const a = audio; audio = null;
  a.s.getTracks().forEach(t => t.stop());
  a.ctx.close();
  return a;
}
// 16-bit mono PCM at 16 kHz, base64.
export function mic_stop() {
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
export function set_theme(t) { document.documentElement.dataset.theme = t; }
