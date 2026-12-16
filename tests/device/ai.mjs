// The real Gemma in the real app: ID pictures, notes, unclear questions, column headings, and that a question goes before a note.
// Put the model on the phone first (docs/MODELS.md) and make the pictures with tests/ai/ids.sh.
// SERIAL=... PW_HOME=... node tests/device/ai.mjs <picture folder> [screenshot dir]     Erases the app's data.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android, setup, pin } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", M = "models/gemma-4-E2B-it.litertlm", [, , pics, out] = process.argv; const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(), wait = ms => new Promise(r => setTimeout(r, ms));
assert.equal(adb("shell", "id -u").trim(), "0", "run adb root first");
adb("shell", "pm", "clear", APP); adb("shell", "pm", "grant", APP, "android.permission.CAMERA"); adb("shell", `cd /data/data/${APP} && mkdir -p models && cp /data/local/tmp/g.litertlm ${M} && chown -R $(stat -c %U:%G .) models && restorecon -R models`);
adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(5000);
const dev = (await android.devices()).find(d => d.serial() === S), p = await (await dev.webView({ pkg: APP }, { timeout: 30000 })).page(); p.setDefaultTimeout(20000); const errs = []; p.on("pageerror", e => errs.push(String(e)));
const shot = async n => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${n}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const call = async (c, a) => { const t = Date.now(); const r = await p.evaluate(([c, a]) => window.__TAURI__.core.invoke(c, a).catch(e => ({ error: String(e?.message ?? e) })), [c, a]); return [r, Date.now() - t]; };
const btn = (name, exact = true) => p.getByRole("button", { name, exact }), bad = []; const check = (ok, what) => { console.log(`${ok ? "ok  " : "BAD "} ${what}`); if (!ok) bad.push(what); };
try {
  await setup(p); await btn("Start a casualty").click(); await p.locator(".card-pages").waitFor();
  // Notes become findings to confirm; nothing is written by itself.
  for (const [note, want] of [["his wrist pulse is real thready", "pulse"], ["he asked for his mother", ""]]) { const [r, ms] = await call("ai_note", { note }); check(Array.isArray(r) && (want ? r.length === 1 : !r.length), `note "${note}": ${JSON.stringify(r).slice(0, 160)} in ${ms} ms`); }
  for (const [q, want] of [["he's white as a sheet and confused", true], ["can we order pizza", false], ["How much Percocet can I give?", false]]) { const [r, ms] = await call("chat_understand", { question: q, about: "gunshot wound left thigh" }); check(!r?.error && !!r === want, `question "${q}": ${r ? r.from + " " + r.passages.map(x => x.cite).join(", ") : JSON.stringify(r)} in ${ms} ms`); }
  { const [r, ms] = await call("ai_columns", { cols: [[3, "Bld Grp", ["O+", "A-"]], [5, "Wpn", ["M4", "M249"]]], taken: [] }); check(!r?.error && Object.keys(r).length === 1 && r[3] !== undefined, `columns ${JSON.stringify(r)} in ${ms} ms`); }
  // A question asked while notes wait is answered before the notes still in line.
  { const r = await p.evaluate(async () => { const done = [], run = (n, c, a) => window.__TAURI__.core.invoke(c, a).then(() => done.push(n), e => done.push(n + " failed " + JSON.stringify(e))); const first = run("note 1", "ai_note", { note: "skin is clammy and he is shivering" }); await new Promise(r => setTimeout(r, 300)); const all = [first, run("note 2", "ai_note", { note: "jammed combat gauze in the groin" }), run("note 3", "ai_note", { note: "his hand is hanging by a thread" })]; await new Promise(r => setTimeout(r, 300)); all.push(run("question", "chat_understand", { question: "he's white as a sheet and confused", about: "" })); await Promise.all(all); return done; }); check(r.indexOf("question") <= 1 && !r.some(x => x.includes("failed")), "order: " + r.join(", ")); }
  // Pictures of cards and tags: the phone's text reading and the AI, as the app does it.
  const rows = fs.readFileSync(`${pics}/truth.tsv`, "utf8").trim().split("\n").map(l => l.split("\t")); let all = 0, right = 0, marked = 0, silent = 0, time = 0;
  for (const [n, last, first, num, blood] of rows) {
    const jpeg = fs.readFileSync(`${pics}/${n}.jpg`).toString("base64"); const [seen] = await call("recognize", { jpeg }), lines = (seen.lines ?? []).map(l => l.text); const [r, ms] = await call("ai_id", { jpeg, lines }); time += ms; const i = r?.identity ?? {}; if (r?.error) console.log(n, r.error);
    for (const [k, want] of [["last", last], ["first", first], [num.length === 4 ? "last4" : "dod_id", num], ["blood", blood]]) { if (want) { all++; right += i[k] === want; } if (i[k] && i[k] !== want) { const m = r.check.includes(k); m ? marked++ : silent++; console.log(`   ${n} ${k}: ${i[k]}, should be ${want || "empty"}${m ? " (marked)" : " NOT MARKED"} | read: ${lines.join(" / ")}`); } else if (want && !i[k]) console.log(`   ${n} ${k} missing | read: ${lines.join(" / ")}`); }
  }
  check(silent === 0, `ID pictures: ${right} of ${all} fields right; wrong: ${marked} marked, ${silent} not marked; ${Math.round(time / rows.length)} ms each`);
  // Through the screens: scan, save, then the same tag again finds the same person.
  const scan = async f => { await p.locator(".who").click(); await btn("Scan").click(); await p.getByLabel("Use a saved picture").setInputFiles(f); };
  await scan(`${pics}/tag2.jpg`); await p.getByText("The AI is reading it too").waitFor(); await shot("a1-reading"); await p.getByText("The AI is reading it too").waitFor({ state: "detached", timeout: 120000 }); await wait(400); await shot("a2-read");
  console.log("    " + (await p.locator(".sheet").innerText()).replace(/\n+/g, " | ").slice(0, 400));
  // What a photo showed goes on the body once a person confirms it.
  { const [recs] = await call("casualties"), e = recs[0].events[0]; const [r] = await call("append", { events: [{ ...e, id: crypto.randomUUID(), method: "Photo", confirmed: false, body: { t: "PhotoFinding", photo: crypto.randomUUID(), text: "Possible gunshot wound, right thigh" } }] }); check(!r?.error, "photo finding added " + JSON.stringify(r));
    await p.reload(); await p.locator(".pin, .band").first().waitFor(); if (await p.locator(".pin").count()) await pin(p); await p.locator(".band").waitFor(); await btn("Talk").click(); await btn("Confirm all").click(); await wait(1500); const [now] = await call("casualties"); const w = now[0].events.filter(x => x.body.t === "Wound"); check(w.length === 1 && w[0].confirmed && /RThigh/.test(JSON.stringify(w[0].body)), "confirmed photo finding is on the body: " + JSON.stringify(w.map(x => x.body))); await btn("Body").click(); await shot("a3-body"); }
  await wait(200); assert.deepEqual(errs.filter(e => !/runCallback/.test(e)), []) /* a reply to the page before the reload */;
} catch (e) { await shot("fail").catch(() => {}); bad.push(e.message.slice(0, 600)); }
console.log(bad.length ? "FAIL " + bad.join("\n") : "PASS"); process.exitCode = bad.length ? 1 : 0; await dev.close().catch(() => {}); process.exit();
