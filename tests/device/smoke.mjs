// Drives the installed debug app on an emulator or phone through its web view.
// SERIAL=emulator-5584 PW_HOME=... node tests/device/smoke.mjs [screenshot dir]. Erases the app's data.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert";
import { android, setup, pin } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", out = process.argv[2];
const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString();
const wait = ms => new Promise(r => setTimeout(r, ms));
let dev;
/** Opens the app and attaches to its web view. A connection made before a restart keeps
 *  pointing at the dead process, so each start gets a new one. */
async function start() {
  if (dev) await dev.close().catch(() => {});
  adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`);
  for (let i = 0; ; i++) { const pid = adb("shell", `pidof ${APP} || true`).trim(); if (pid && adb("shell", "cat /proc/net/unix").includes(`webview_devtools_remote_${pid}`)) break; assert(i < 40, "app did not open"); await wait(500); }
  dev = (await android.devices()).find(d => d.serial() === S); assert(dev, "no device " + S);
  const w = await dev.webView({ pkg: APP }, { timeout: 20000 }); const p = await w.page();
  p.setDefaultTimeout(15000); p.errors = []; p.on("pageerror", e => p.errors.push(String(e))); p.on("console", m => m.type() === "error" && p.errors.push(m.text()));
  return p;
}
const shot = async (p, n) => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${n}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const step = m => console.log("ok  " + m);
adb("shell", "pm", "clear", APP); adb("shell", "pm", "grant", APP, "android.permission.CAMERA"); adb("shell", "pm", "grant", APP, "android.permission.RECORD_AUDIO");
let p = await start();
try {
  await p.getByLabel("Your name (Last, First)").waitFor(); await shot(p, "d1-setup"); await setup(p); step("first run, PIN set");
  await p.getByRole("button", { name: "Start a casualty" }).click(); await p.locator(".card-pages").waitFor();
  const t = Date.now(); await p.getByRole("button", { name: "Tourniquet right leg now" }).click(); await p.getByRole("button", { name: "Undo" }).waitFor(); step(`tourniquet recorded, ${Date.now() - t} ms to screen`);
  await wait(600); await shot(p, "d2-card"); assert.deepEqual(p.errors, []);
  adb("shell", "am", "force-stop", APP); await wait(1000); p = await start();
  await p.locator(".pin").waitFor(); await shot(p, "d3-locked"); step("locked after the process was killed");
  await pin(p, "000000"); await wait(2500); assert(await p.locator(".pin").isVisible()); step("wrong PIN refused");
  await pin(p); await p.locator(".card-pages, .board, .band").first().waitFor(); await wait(800); await shot(p, "d4-back");
  assert.match(await p.locator("body").innerText(), /TQ R Leg/); step("tourniquet still there after restart");
  assert.deepEqual(p.errors, []); console.log("PASS");
} catch (e) { await shot(p, "fail"); console.log("FAIL", e.message.slice(0, 900), p.errors); process.exitCode = 1; } finally { await dev.close().catch(() => {}); process.exit(); }
