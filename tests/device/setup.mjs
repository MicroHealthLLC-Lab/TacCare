// First run as a person does it: real touches through Android, the keyboard open, and a
// fingerprint. SERIAL=emulator-5584 PW_HOME=... node tests/device/setup.mjs [screenshot dir]
// Emulator only: it sets the phone's own PIN to 1111, adds a fingerprint, and removes both.
import fs from "node:fs"; import assert from "node:assert"; import { android } from "../ui/lib.mjs"; import { S, APP, adb, wait, enroll } from "./emu.mjs";
const out = process.argv[2];
let dev; async function start() { if (dev) await dev.close().catch(() => {}); adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(3500); dev = (await android.devices()).find(d => d.serial() === S); const p = await (await dev.webView({ pkg: APP }, { timeout: 20000 })).page(); p.setDefaultTimeout(12000); return p; }
const step = m => console.log("ok  " + m); let p, off = 0;
const tap = async l => { await l.waitFor(); await l.scrollIntoViewIfNeeded(); await wait(250); const b = await l.boundingBox(), r = await p.evaluate(() => devicePixelRatio); adb("shell", "input", "tap", `${Math.round((b.x + b.width / 2) * r)}`, `${Math.round((b.y + b.height / 2) * r + off)}`); await wait(500); };
const shot = async n => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${n}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const btn = (n, exact = false) => p.getByRole("button", { name: n, exact }), keys = () => /mInputShown=true/.test(adb("shell", "dumpsys", "input_method"));
try {
  await enroll(); step("emulator has a fingerprint"); adb("shell", "settings", "put", "secure", "show_ime_with_hard_keyboard", "1"); adb("shell", "pm", "clear", APP); p = await start();
  // Where the page starts on the glass: the status bar's height, unless the page runs under it.
  const [sw, sh] = adb("shell", "wm", "size").match(/(\d+)x(\d+)/).slice(1).map(Number), ph = await p.evaluate(() => innerHeight * devicePixelRatio); off = sh - ph < 10 ? 0 : +(adb("shell", "dumpsys", "window").match(/statusBars[^\n]*?frame=\[0,0\]\[\d+,(\d+)\]/) || [0, 136])[1];
  await tap(p.getByLabel("Your name")); assert(keys(), "keyboard did not open"); adb("shell", "input", "text", "TEST,%sMEDIC"); await wait(400);
  await tap(btn("Next", true)); await p.getByText("Choose your role.").waitFor(); await shot("s1-missing"); step("Next, with the keyboard open, says what is missing");
  await tap(btn(/^Role:/)); await tap(p.getByRole("option", { name: "Medic", exact: true })); await tap(btn(/^Service:/)); await tap(p.getByRole("option", { name: /^Army/ }));
  await tap(btn(/^Unit:/)); await tap(p.locator(".find input")); adb("shell", "input", "text", "c%s1-75"); await wait(600); await shot("s2-unit"); await tap(p.getByRole("option", { name: "C Co, 1-75 RGR" })); await btn("Unit: C Co, 1-75 RGR").waitFor(); step("unit found by typing part of it");
  await shot("s3-filled"); await tap(btn("Next", true)); for (let i = 0; i < 2; i++) for (const d of "271828") await tap(p.locator(".pin .keys button", { hasText: new RegExp(`^${d}$`) })); step("PIN entered twice"); await tap(btn("Skip"));
  await btn("Turn on").waitFor(); await shot("s4-finger"); await tap(btn("Turn on")); await wait(1500); adb("emu", "finger", "touch", "1"); await wait(400); adb("emu", "finger", "remove"); await btn("Start a casualty").waitFor(); await shot("s5-home"); step("fingerprint turned on");
  adb("shell", "am", "force-stop", APP); await wait(800); p = await start(); await wait(1200); const t = Date.now(); adb("emu", "finger", "touch", "1"); await wait(300); adb("emu", "finger", "remove"); await btn("Start a casualty").waitFor(); step(`opened with a fingerprint, ${Date.now() - t} ms`);
  adb("shell", "am", "force-stop", APP); await wait(800); p = await start(); adb("emu", "finger", "touch", "9"); await wait(1500); adb("emu", "finger", "remove"); assert.equal(await btn("Start a casualty").count(), 0, "a stranger's finger opened it"); step("another finger does not open it");
  console.log("PASS");
} catch (e) { if (p) await shot("fail").catch(() => {}); console.log("FAIL", e.message.slice(0, 600)); process.exitCode = 1; } finally { adb("shell", "input", "keyevent", "HOME"); try { adb("shell", "locksettings", "clear", "--old", "1111"); } catch {} if (dev) await dev.close().catch(() => {}); process.exit(); }
