// Hands a casualty from one phone to another over Bluetooth, with a typed code and with a ticket.
// GIVER=emulator-5584 TAKER=emulator-5586 PW_HOME=... node tests/device/handoff.mjs [screenshot dir]. Erases the app's data on both.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android, setup } from "../ui/lib.mjs";
const APP = "com.microhealth.taccare", out = process.argv[2], wait = ms => new Promise(r => setTimeout(r, ms)), step = m => console.log("ok  " + m); const devs = []; const P = {};
async function phone(name, S) {
  const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(); adb("shell", "pm", "clear", APP);
  for (const g of ["BLUETOOTH_SCAN", "BLUETOOTH_ADVERTISE", "BLUETOOTH_CONNECT", "CAMERA", "RECORD_AUDIO"]) adb("shell", "pm", "grant", APP, "android.permission." + g);
  adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(6000); const d = (await android.devices()).find(d => d.serial() === S); devs.push(d);
  const p = await (await d.webView({ pkg: APP }, { timeout: 30000 })).page(); p.setDefaultTimeout(20000); await setup(p); P[name] = p; return p;
}
const call = (p, c, a = {}) => p.evaluate(([c, a]) => window.__TAURI__.core.invoke(c, a), [c, a]);
const shot = async (n, m) => { if (out) { const c = await P[n].context().newCDPSession(P[n]); fs.writeFileSync(`${out}/${m}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const btn = (p, name, exact = false) => p.getByRole("button", { name, exact }); const type = async (p, t) => { await btn(p, "Talk", true).click(); await p.getByLabel("Type what happened").fill(t); await btn(p, "Add", true).click(); await p.locator(".unsure-row").first().waitFor(); };
const recs = async p => Object.fromEntries((await call(p, "casualties")).map(r => [r.id, r.events]));
try {
  const g = await phone("giver", process.env.GIVER), t = await phone("taker", process.env.TAKER); step("two phones ready");
  await btn(g, "Start a casualty").click(); await type(g, "gunshot wound right thigh, tourniquet right leg at 1432"); const [id] = Object.keys(await recs(g));
  // 400 KB that does not compress, about what a photo takes.
  const jpeg = Buffer.from(Array.from({ length: 400_000 }, () => Math.random() * 256)).toString("base64"); await call(g, "photo_add", { casualty: id, id: "11111111-1111-4111-8111-111111111111", jpeg, thumb: jpeg.slice(0, 8000) });
  const e = { ...(await recs(g))[id][0], id: "22222222-2222-4222-8222-222222222222", body: { t: "Photo", photo: "11111111-1111-4111-8111-111111111111" } }; await call(g, "append", { events: [e] });
  await btn(g, "Menu").click(); await g.locator(".sheet").getByRole("button", { name: /^Hand off/ }).click(); await g.locator(".or-code .code").waitFor(); const name = await g.locator(".or-code span b").innerText(); await shot("giver", "h1-give"); step(`giver shows a code and is called ${name}`);
  await btn(t, /^Receive a casualty/).click(); await btn(t, new RegExp(`^${name}`)).waitFor(); await shot("taker", "h2-near"); step("receiver sees it nearby");
  const enter = async c => { for (const d of c) await t.locator(".sheet .keys button", { hasText: new RegExp(`^${d}$`) }).click(); };
  await btn(t, new RegExp(`^${name}`)).click(); let code = (await g.locator(".or-code .code").innerText()).replace(/\D/g, ""); await enter(code === "000000" ? "000001" : "000000"); await t.getByText("does not match").waitFor(); assert.equal(Object.keys(await recs(t)).length, 0); await g.getByText("wrong code").waitFor(); await shot("taker", "h3-wrong"); step("a wrong code gets nothing, and the giver is told");
  await wait(1500); const t0 = Date.now(); code = (await g.locator(".or-code .code").innerText()).replace(/\D/g, ""); await enter(code); await t.locator(".band").waitFor({ timeout: 90000 }); step(`typed code: received in ${((Date.now() - t0) / 1000).toFixed(1)} s`); await g.locator(".taker.done").waitFor(); await shot("giver", "h4-done"); await shot("taker", "h5-card");
  const [a, b] = [(await recs(g))[id], (await recs(t))[id]]; assert.deepEqual(a.map(e => e.id).sort(), b.map(e => e.id).sort()); assert(a.some(e => JSON.stringify(e.body).includes("Handover") || JSON.stringify(e).includes("over")), "no handover entry"); const pic = await call(t, "photo_get", { id: "11111111-1111-4111-8111-111111111111", thumb: false }).catch(() => ""); assert(pic === jpeg, `photo differs: ${pic.length} of ${jpeg.length}`); step(`same ${a.length} entries on both, photo identical`);
  await type(t, "pulse 120, blood pressure 90 over 60"); await g.locator(".sheet").getByRole("button", { name: "Close" }).first().click();
  // Now back the other way with the QR code's own text.
  await btn(t, "Menu").click(); await t.locator(".sheet").getByRole("button", { name: /^Hand off/ }).click(); await t.locator(".or-code .code").waitFor(); const ticket = (await call(t, "give_state")).ticket; assert.match(ticket, /^TC2\//);
  await btn(g, "Menu").click(); await g.locator(".sheet").getByRole("button", { name: /^Receive/ }).click(); await g.getByText("Or pick a phone nearby").waitFor(); const t1 = Date.now(); await call(g, "take_join", { ticket }); await t.locator(".taker.done").waitFor({ timeout: 60000 }); step(`QR ticket, back the other way: ${((Date.now() - t1) / 1000).toFixed(1)} s`); await wait(1200);
  const [c, d] = [(await recs(g))[id], (await recs(t))[id]]; assert.deepEqual(c.map(e => e.id).sort(), d.map(e => e.id).sort()); assert(c.length > a.length && JSON.stringify(c).includes("120")); step("care added by the second person is on the first phone too");
  await t.locator(".sheet").getByRole("button", { name: "Close" }).first().click(); await wait(1200); assert.equal((await call(t, "give_state")).state, ""); step("closing the screen ends the offer"); console.log("PASS");
} catch (e) { for (const n in P) await shot(n, "fail-" + n).catch(() => {}); console.log("FAIL", e.message.slice(0, 700)); process.exitCode = 1; } finally { for (const d of devs) await d.close().catch(() => {}); process.exit(); }
