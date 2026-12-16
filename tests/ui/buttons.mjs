// Taps every button on every screen with a finger and fails if nothing happens, if it is
// covered by something else, or if it is too small. Also runs setup with the keyboard open.
import assert from "node:assert"; import { serve, launch, open, setup, choose } from "./lib.mjs";
const [s, url] = await serve(); const b = await launch(); const bad = []; let taps = 0;
const btn = (p, name, exact = false) => p.getByRole("button", { name, exact });
// What a person could notice: text, pressed states, values, styles that show state.
const look = p => p.evaluate(() => JSON.stringify([document.querySelector(".root").outerHTML, [...document.querySelectorAll("input,select,textarea")].map(i => i.value), [...document.querySelectorAll(".sheet-body,.card-pages,.gate-body")].map(e => e.scrollTop), window.__calls]));
const SCREENS = {
  setup: async p => {}, "setup, role list": async p => btn(p, /^Role:/).tap(), "setup, unit list": async p => { await btn(p, /^Unit:/).tap(); await p.locator(".find input").fill("ranger"); },
  "setup, unit parts": async p => { await btn(p, /^Unit:/).tap(); await p.locator(".find input").fill("ranger"); await p.getByRole("option").first().tap(); },
  home: async p => setup(p), menu: async p => { await setup(p); await btn(p, "Menu").tap(); },
};
const TAG = new URL("../device/fixtures/dogtag.jpg", import.meta.url).pathname;
const say = async (p, t) => { await btn(p, "Talk", true).tap(); await p.getByLabel("Type what happened").fill(t); await btn(p, "Add", true).tap(); };
const hurt = async p => { await card(p); await say(p, "gunshot wound left chest"); await p.locator(".to-do").waitFor(); };
const card = async p => { await setup(p); await btn(p, "Start a casualty").tap(); };
Object.assign(SCREENS, {
  "card, front": card, "card, back": async p => { await card(p); await btn(p, "Treatments").tap(); }, body: async p => { await card(p); await btn(p, "Body", true).tap(); }, talk: async p => { await card(p); await btn(p, "Talk", true).tap(); },
  chat: async p => { await card(p); await btn(p, "Chat", true).tap(); }, "chat, answered": async p => { await card(p); await btn(p, "Chat", true).tap(); await btn(p, "When can a tourniquet come off?").tap(); await p.locator(".told.quoted").waitFor(); }, "chat, which": async p => { await card(p); await btn(p, "Chat", true).tap(); await p.getByLabel("Ask about this casualty or TCCC").fill("pack a wound"); await btn(p, "Ask", true).tap(); await p.locator(".which").waitFor(); }, "chat, voice": async p => { await card(p); await btn(p, "Chat", true).tap(); await btn(p, "How TacCare listens").tap(); },
  walk: async p => { await card(p); await btn(p, "Chat", true).tap(); await btn(p, /^Walk me through/).tap(); await btn(p, "No", true).tap(); }, "walk, places": async p => { await card(p); await btn(p, "Chat", true).tap(); await btn(p, /^Walk me through/).tap(); await btn(p, "No", true).tap(); await btn(p, "Yes", true).tap(); },
  identity: async p => { await card(p); await btn(p, /Add identity/).tap(); }, allergies: async p => { await card(p); await btn(p, /Add identity/).tap(); await btn(p, /^Allergies:/).tap(); },
  ranks: async p => { await card(p); await btn(p, /Add identity/).tap(); await btn(p, /^Rank:/).tap(); },
  "menu with a casualty": async p => { await card(p); await btn(p, "Menu").tap(); }, handoff: async p => { await card(p); await btn(p, "Menu").tap(); await btn(p, /^Hand off/).tap(); },
  roster: async p => { await setup(p); await btn(p, /^Unit roster/).tap(); },
  ...Object.fromEntries(["Sync", "Storage", "Display", "Security", "AI", "You", "About"].map(t => [`settings, ${t}`, async p => { await setup(p); await btn(p, "Menu").tap(); await btn(p, /^Settings/).tap(); await btn(p, t, true).tap(); }])),
  next: async p => { await hurt(p); await p.locator(".to-do").tap(); }, "next, read by the AI": async p => { await hurt(p); await say(p, "wrist pulse is thready and I cranked a strap on the leg"); await btn(p, "Confirm all").tap(); await p.waitForTimeout(6500); await p.locator(".to-do").tap(); await p.locator(".offer").first().waitFor(); },
  find: async p => { await hurt(p); await btn(p, "New casualty").tap(); await btn(p, "Find a record").tap(); await p.locator(".record").nth(1).waitFor(); },
  scan: async p => { await card(p); await btn(p, /Add identity/).tap(); await btn(p, "Scan", true).tap(); await p.locator(".frame").waitFor(); }, "scan, read": async p => { await card(p); await btn(p, /Add identity/).tap(); await btn(p, "Scan", true).tap(); await p.getByLabel("Use a saved picture").setInputFiles(TAG); await p.locator(".field.unsure").waitFor(); },
  medicine: async p => { await card(p); await btn(p, "Treatments").tap(); await btn(p, /Add analgesic/i).tap(); }, vitals: async p => { await card(p); await btn(p, "Vitals", true).first().tap(); },
});
// Pressing the choice already made may change nothing; these open the system's own screen.
// "Say again" only makes sound, which this test cannot see.
const FINE = /^(Say again|Choose a file|Choose the certificate|Share|Print|Copy|PDF)/;
const only = process.argv[2];
const todo = Object.entries(SCREENS).filter(([n]) => !only || n.includes(only));
await Promise.all(Array.from({ length: 6 }, async () => { for (let next; (next = todo.shift());) await screen(...next); }));
async function screen(name, go) {
  const fresh = async () => { const p = await open(b, url + (/AI|scan/.test(name) ? "?ai" : ""), 390, 844); p.setDefaultTimeout(9000); await p.evaluate(() => { window.__calls = 0; for (const k of ["open", "print"]) window[k] = () => window.__calls++; HTMLInputElement.prototype.click = () => window.__calls++; }); await go(p); await p.waitForTimeout(350); return p; };
  let p; try { p = await fresh(); } catch (e) { bad.push(`${name}: could not open it: ${e.message.split("\n")[0]}`); return; }
  const top = () => p.locator(".picker").count().then(async n => n ? ".picker button" : await p.locator(".sheet").count() ? ".sheet button" : ".root button");
  const sel = await top(); const n = await p.locator(sel).count(); let dirty = false; const seen = new Set();
  for (let i = 0; i < n; i++) {
    if (dirty) { await p.context().close(); p = await fresh(); dirty = false; }
    const l = p.locator(sel).nth(i); if (!await l.isVisible() || await l.isDisabled()) continue;
    const label = ((await l.getAttribute("aria-label")) || (await l.innerText())).replace(/\s+/g, " ").trim(); const kind = await l.evaluate(e => e.className.toString().split(" ")[0] + e.closest("div,section,nav,header,footer").className);
    // Long lists: the first three rows stand for the rest.
    const c = [...seen].filter(k => k === kind || k.startsWith(kind + "#")).length; if (kind.startsWith("opt") && c >= 3) continue; seen.add(kind + "#" + c);
    if (FINE.test(label)) continue;
    const on = (await l.getAttribute("aria-pressed")) === "true" || (await l.getAttribute("aria-selected")) === "true" || /\bon\b/.test(await l.getAttribute("class") || "");
    await l.evaluate(e => e.scrollIntoView({ block: "center" })); const box = await l.boundingBox(); if (box.height < 44 || box.width < 36) bad.push(`${name}: "${label}" is ${Math.round(box.width)}x${Math.round(box.height)}`);
    const hit = await l.evaluate(e => { const r = e.getBoundingClientRect(), t = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return !!t && (e.contains(t) || t.contains(e)); });
    if (!hit) { bad.push(`${name}: "${label}" is covered`); continue; }
    const before = await look(p); try { await l.tap({ timeout: 2500 }); } catch (e) { bad.push(`${name}: "${label}" cannot be tapped`); dirty = true; continue; }
    taps++; let after = before; for (let t = 0; t < 12 && after === before; t++) { await p.waitForTimeout(60); after = await look(p); }
    if (after === before && !on) bad.push(`${name}: "${label}" does nothing`); dirty = after !== before;
  }
  if (p.errors.length) bad.push(`${name}: ${p.errors[0]}`); await p.context().close(); console.log(`    ${name}: ${n} buttons`);
}
// Setup with the on-screen keyboard taking half the height, as it does on a real phone.
if (!only) { const p = await open(b, url, 390, 440); p.setDefaultTimeout(4000); await p.getByLabel("Your name").fill("TEST, MEDIC"); await btn(p, "Next").tap(); assert.match(await p.getByRole("alert").innerText(), /role/); await choose(p, "Role", "Medic"); await btn(p, "Next").tap(); await p.locator(".pin").waitFor(); await p.context().close(); console.log("ok  setup works with the keyboard open, and Next says what is missing"); }
await b.close(); s.close(); bad.forEach(x => console.log("FAIL", x)); console.log(bad.length ? `${bad.length} problems in ${taps} taps` : `PASS ${taps} taps`); process.exit(bad.length ? 1 : 0);
