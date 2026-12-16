// Walks the main jobs in a browser, on phone, small phone, foldable and tablet sizes.
// trunk build --release (in ui/), then: PW_HOME=<dir with playwright> node tests/ui/flow.mjs
import assert from "node:assert"; import path from "node:path"; import { serve, launch, open, setup } from "./lib.mjs";
const ROSTER = path.resolve(import.meta.dirname, "../../docs/roster"); const [s, url] = await serve(); const b = await launch();
const btn = (p, name, exact = false) => p.getByRole("button", { name, exact });
try {
  for (const [w, h] of [[320, 568], [390, 844], [720, 840], [1280, 800], [844, 390], [640, 360]]) {
    const p = await open(b, url, w, h); p.setDefaultTimeout(8000); await setup(p); await btn(p, "Start a casualty").click(); await btn(p, "Tourniquet right leg now").click();
    await btn(p, "Undo").waitFor(); assert.match(await p.locator("body").innerText(), /TQ R Leg/);
    for (const m of ["Body", "Talk", "Card"]) { await btn(p, m, true).click(); assert(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${m} is wider than ${w}`); }
    assert(await p.getByText("TQ R Leg").first().evaluate(n => { const r = n.getBoundingClientRect(), e = document.elementFromPoint(r.x + r.width / 2, r.bottom - 3); return e && (n.contains(e) || e.contains(n)) && r.right <= innerWidth; }), `tourniquet timer hidden at ${w}x${h}`);
    // With the Undo panel up, nothing that records care may be under it.
    await btn(p, "Body", true).click(); await btn(p, "Undo").waitFor(); const hid = await p.evaluate(() => [...document.querySelectorAll(".rail button")].filter(b => { const r = b.getBoundingClientRect(), e = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return !e || !b.contains(e); }).length); assert.equal(hid, 0, `${hid} treatment buttons covered at ${w}x${h}`);
    assert.deepEqual(p.errors, []); await p.context().close(); console.log(`ok  ${w}x${h}`);
  }
  const p = await open(b, url); p.setDefaultTimeout(8000); await setup(p);
  await btn(p, "Menu").click(); await p.locator(".sheet").getByRole("button", { name: /^Unit roster/ }).click(); await p.locator("input[type=file]").setInputFiles(`${ROSTER}/roster-example.xlsx`); await btn(p, "Load 4").click(); await p.locator(".sheet > header .tool").click();
  await btn(p, "Start a casualty").click(); await btn(p, /Add identity/).click(); await p.getByPlaceholder("Name or ID").fill("test-a"); await p.locator(".person").first().click();
  await p.getByText("TEST-ADAMS, JORDAN").first().waitFor(); console.log("ok  roster import fills the card");
  const mic = btn(p, /Hold to talk/); await mic.dispatchEvent("pointerdown"); await p.waitForTimeout(800); await mic.dispatchEvent("pointerup"); await p.locator(".unsure-row").first().waitFor();
  assert.match(await p.locator("body").innerText(), /to confirm/); await btn(p, "Confirm all").click(); assert.doesNotMatch(await p.locator("body").innerText(), /\d+ to confirm/); console.log("ok  dictation waits for confirmation");
  await btn(p, "Menu").click(); await btn(p, /^Hand off/).click(); await p.locator(".or-code .code").waitFor(); await btn(p, "MIST", true).click(); assert.match(await p.locator(".sheet").innerText(), /right leg/i); assert.deepEqual(p.errors, []); console.log("ok  handoff\nPASS");
} catch (e) { console.log("FAIL", e.message.slice(0, 800)); process.exitCode = 1; } finally { await b.close(); s.close(); }
