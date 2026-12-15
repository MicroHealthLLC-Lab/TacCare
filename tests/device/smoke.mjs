// Drives the installed debug app on an emulator or phone through its web view.
// SERIAL=emulator-5584 PW_HOME=... node tests/device/smoke.mjs [screenshot dir]. Erases the app's data.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert";
import { android, setup, pin } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", out = process.argv[2];
const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString();
// The app's own files: run-as for a debug build, root (adb root) for a minified one.
const AS = adb("shell", "id -u").trim() === "0" ? `cd /data/data/${APP} &&` : `run-as ${APP}`;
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
  await p.getByLabel("Your name").waitFor(); await shot(p, "d1-setup"); await setup(p); step("first run, PIN set");
  await p.getByRole("button", { name: "Start a casualty" }).click(); await p.locator(".card-pages").waitFor();
  const t = Date.now(); await p.getByRole("button", { name: "Tourniquet right leg now" }).click(); await p.getByRole("button", { name: "Undo" }).waitFor(); step(`tourniquet recorded, ${Date.now() - t} ms to screen`);
  await wait(600); await shot(p, "d2-card"); assert.deepEqual(p.errors, []);
  adb("shell", "am", "force-stop", APP); await wait(1000); p = await start();
  await p.locator(".pin").waitFor(); await shot(p, "d3-locked"); step("locked after the process was killed");
  await pin(p, "000000"); await wait(2500); assert(await p.locator(".pin").isVisible()); step("wrong PIN refused");
  await pin(p); await p.locator(".card-pages, .board, .band").first().waitFor(); await wait(800); await shot(p, "d4-back");
  assert.match(await p.locator("body").innerText(), /TQ R Leg/); step("tourniquet still there after restart");
  const file = f => fs.readFileSync(new URL(`fixtures/${f}`, import.meta.url)); const call = async (c, a) => { const t = Date.now(); const r = await p.evaluate(([c, a]) => window.__TAURI__.core.invoke(c, a), [c, a]); return [r, Date.now() - t]; };
  for (const [i, want] of [[1, /gunshot wound right thigh.*1432/i], [2, /ketamine.*20.*90.*60/i], [3, /needle decompression right chest.*txa/i]]) {
    const [{ text: t, sure }, ms] = await call("transcribe", { pcm: file(`speech${i}.wav`).subarray(44).toString("base64") }); assert(sure, t); assert.match(t, want); step(`heard in ${ms} ms: ${t}`);
  }
  let [seen, ms] = await call("recognize", { jpeg: file("dogtag.jpg").toString("base64"), codes: false }); let text = seen.lines.map(l => l.text).join(" | "); assert.match(text, /TEST-ADAMS/); assert.match(text, /9999900001/); step(`dog tag read in ${ms} ms: ${text}`);
  [seen, ms] = await call("recognize", { jpeg: file("codes.jpg").toString("base64"), codes: true }); assert.deepEqual([...seen.barcodes].sort(), ["TACCARE-TEST-0417", "TC1:test"]); step(`both barcodes read in ${ms} ms`);
  [seen, ms] = await call("read_pdf", { pdf: file("roster.pdf").toString("base64") }); text = seen.lines.map(l => l.text).join(" "); for (const n of ["TEST-ADAMS", "TEST-BAKER", "TEST-CRUZ"]) assert(text.includes(n), text); step(`PDF roster read in ${ms} ms`);
  const [recs] = await call("casualties"); await call("export_pdf", { casualty: recs[0].id, offset: 0 }); await wait(2000); assert.match(adb("shell", "dumpsys", "activity", "activities"), /ChooserActivity/); adb("shell", "input", "keyevent", "BACK"); step("PDF export opens the share sheet");
  if (process.env.FHIR_PORT) { // a FHIR server on this computer, reached through adb
    const port = process.env.FHIR_PORT; adb("reverse", `tcp:${port}`, `tcp:${port}`);
    await call("secret_put", { k: "server", v: { url: `http://localhost:${port}/fhir`, auth: "none", adapter: "fhir", download: true } });
    [seen] = await call("sync_test"); assert(seen.ok, seen.message); [seen, ms] = await call("sync_now"); assert(seen.ok && seen.sent >= 2 && !seen.kept_back.length, JSON.stringify(seen)); step(`synced ${seen.sent} entries in ${ms} ms: ${seen.message}`);
    const [u] = await call("usage"); assert.equal(u.unsynced_entries, 0);
    // Close, sync, remove to save space, then bring back through the screens.
    const old = (await call("casualties"))[0][0], id = old.id, e0 = old.events[0], uid = () => crypto.randomUUID(), pic = uid(), jpeg = file("dogtag.jpg").toString("base64");
    const mine = b => ({ ...e0, id: uid(), at: Date.now(), recorded: Date.now(), confirmed: true, body: b });
    await call("photo_add", { casualty: id, id: pic, jpeg, thumb: jpeg.slice(0, 400) });
    await call("append", { events: [mine({ t: "Photo", photo: pic, caption: null }), mine({ t: "Closed" })] });
    [seen] = await call("sync_now"); assert(seen.ok && seen.photos === 1, JSON.stringify(seen));
    const n0 = (await call("casualties"))[0].find(r => r.id === id).events.length; const [freed] = await call("offload_now"); assert(freed > 10000, `freed ${freed}`);
    assert(!(await call("casualties"))[0].some(r => r.id === id)); assert.equal((await call("stubs"))[0].length, 1);
    await p.getByRole("button", { name: "Menu" }).click(); await p.getByRole("button", { name: /^Settings/ }).click(); await p.getByRole("button", { name: "Storage", exact: true }).click();
    await shot(p, "d8-removed"); await p.getByRole("button", { name: /^Bring back C/ }).click(); await p.getByText(/is back on this phone/).waitFor(); await shot(p, "d9-back");
    const back = (await call("casualties"))[0].find(r => r.id === id); assert.equal(back.events.length, n0); assert.equal((await call("photo_get", { id: pic, thumb: false }))[0], jpeg, "photo changed on the way"); step(`removed to free ${Math.round(freed / 1024)} KB and brought back whole, photo included`);
    // Someone another system registered.
    const num = String(Date.now()).slice(-10), post = (k, v) => fetch(`http://localhost:${port}/fhir/${k}`, { method: "POST", headers: { "content-type": "application/fhir+json" }, body: JSON.stringify(v) }).then(r => r.json());
    const pt = await post("Patient", { resourceType: "Patient", identifier: [{ system: "urn:oid:2.16.840.1.113883.3.42.10001.100001.12", value: num }], name: [{ family: "Test-Server", given: ["Riley"] }], gender: "male" }); await post("AllergyIntolerance", { resourceType: "AllergyIntolerance", patient: { reference: `Patient/${pt.id}` }, code: { text: "Penicillin" } });
    const [who, t2] = await call("people_search", { q: num }); assert.equal(who.length, 1, JSON.stringify(who)); assert.equal(who[0].last, "TEST-SERVER"); assert.equal(who[0].allergies, "Penicillin"); step(`person found on the server in ${t2} ms`);
  }
  const inode = () => adb("shell", `${AS} stat -c %i vault/records.db`).trim(); const before = inode(); const [, wiped] = await call("wipe");
  assert.equal((await call("boot"))[0].state, "setup"); assert.equal((await call("stubs").catch(() => [[]]))[0].length, 0); assert.equal(adb("shell", `${AS} ls vault/photos`).trim(), ""); assert(!adb("shell", `${AS} ls vault`).includes("vault.json"), "the old keys are still there");
  assert.equal(adb("shell", `${AS} grep -rlaE 'TEST, MEDIC|TEST-ADAMS|9999900001' . 2>/dev/null || true`).trim(), "", "readable details left behind"); step(`emergency wipe in ${wiped} ms: keys, records and photos gone${inode() === before ? "" : ", new database file"}`);
  assert.deepEqual(p.errors, []); console.log("PASS");
} catch (e) { await shot(p, "fail"); console.log("FAIL", e.message.slice(0, 900), p.errors); process.exitCode = 1; } finally { await dev.close().catch(() => {}); process.exit(); }
