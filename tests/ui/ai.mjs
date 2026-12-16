// Next steps, evacuation, notes read by the AI, ID photos, matching and record search. The AI's answers are canned here.
// trunk build --release (in ui/), then: PW_HOME=... node tests/ui/ai.mjs [screenshot dir]
import assert from "node:assert"; import path from "node:path"; import { serve, launch, open, setup } from "./lib.mjs";
const out = process.argv[2], [s, url] = await serve(), b = await launch(); const btn = (p, name, exact = true) => p.getByRole("button", { name, exact });
const TAG = path.resolve(import.meta.dirname, "../device/fixtures/dogtag.jpg"); let at = "";
try {
  for (const [w, h, name] of [[390, 844, "phone"], [320, 568, "small"], [844, 390, "wide"], [1180, 820, "tablet"]]) for (const theme of name === "phone" ? ["light", "dark"] : ["light"]) {
    at = `${name} ${theme}`; const p = await open(b, url + "?ai", w, h, { colorScheme: theme }); p.setDefaultTimeout(7000); const shot = async m => { at = `${name} ${theme} ${m}`; if (out) { await p.waitForTimeout(250); await p.screenshot({ path: `${out}/${name}-${theme}-${m}.png` }); } const o = await p.evaluate(() => [...document.querySelectorAll(".sheet *, .next-line *, .strip *, .chat *")].filter(e => { const r = e.getBoundingClientRect(); return r.width && !e.closest(".chips") && !e.closest("svg") && !e.closest(".viewer") && (r.right > innerWidth + 1 || r.left < -1); }).map(e => e.className || e.tagName)); assert.deepEqual(o, [], "runs off the side"); };
    const type = async t => { await btn(p, "Talk").click(); await p.getByLabel("Type what happened").fill(t); await btn(p, "Add").click(); };
    await setup(p); await btn(p, "Start a casualty").click(); assert.equal(await p.locator(".next-line").count(), 0, "an empty card gives no advice");
    // A wound in the chest: the line names the step, one tap says it is done.
    await type("gunshot wound left chest"); await p.locator(".next-line").waitFor(); await shot("1-line"); await p.locator(".to-do").click(); await p.getByRole("dialog", { name: "What to do next" }).waitFor(); await shot("2-next");
    const n0 = await p.locator(".advice").count(); await p.locator(".advice", { hasText: /seal/i }).first().getByRole("button", { name: /^Done/ }).click(); await p.waitForTimeout(150); if (await p.getByRole("dialog", { name: /which side/ }).count()) await btn(p, /^Left/, false).first().click(); else await p.waitForFunction(n => document.querySelectorAll(".advice").length !== n, n0);
    if (!await p.getByRole("dialog", { name: "What to do next" }).count()) await p.locator(".to-do").click();
    assert.equal(await p.locator(".advice h4", { hasText: /^(Put|Place|Apply).*chest seal/i }).count(), 0, "the seal is still asked for");
    await p.getByText("Suggested: Urgent").waitFor(); await btn(p, "Set Urgent").click(); await p.locator(".band .evac", { hasText: "Urgent" }).waitFor(); assert.equal(await p.getByText("Suggested: Urgent").count(), 0);
    const first = await p.locator(".advice h4").first().innerText(); await p.locator(".advice").first().getByRole("button", { name: "Not now" }).click(); assert.notEqual(await p.locator(".advice h4").first().innerText(), first, "Not now did nothing");
    await btn(p, "Close").first().click();
    // A note in plain words: the AI offers, a person decides.
    await type("his wrist pulse is thready and I cranked a strap on the leg"); await p.waitForTimeout(400); await btn(p, "Confirm all").click(); await p.waitForFunction(() => /found in your notes|\+/.test(document.querySelector(".next-line")?.innerText ?? ""), null, { timeout: 12000 }); await p.locator(".to-do").click(); await p.getByText("Is this right?").waitFor(); await shot("3-found");
    await p.locator(".offer", { hasText: "Radial pulse weak" }).getByRole("button", { name: "Yes" }).click(); const leg = p.locator(".offer", { hasText: /tourniquet/i }); if (await leg.count()) await leg.getByRole("button", { name: "Left" }).click(); await p.waitForFunction(() => !document.querySelector(".offer")); await p.locator(".advice h4", { hasText: /shock|blood|IV/i }).first().waitFor(); await btn(p, "Close").first().click();
    await btn(p, "Card").click(); assert.match(await p.locator(".pane-main").innerText(), /left leg|L Leg/i);
    // Chat knows the casualty.
    await btn(p, "Chat").click(); const ask = async t => { await p.getByLabel("Ask about this casualty or TCCC").fill(t); await btn(p, "Ask").click(); }; await ask("What do I do next?"); await p.locator(".told.care").waitFor(); await ask("what evac category should he be"); await p.getByText(/The card points to Urgent/).last().waitFor(); await ask("When can the tourniquet come off?"); await p.locator(".here").first().waitFor(); await ask("he is squirting everywhere"); await p.getByText("Looking closer").waitFor(); await p.getByText(/limb tourniquet to control/).waitFor(); await shot("4-chat");
    // An answer the word lists do not know.
    await btn(p, /^(Walk me through|Carry on)/).click(); await p.locator(".step h2").waitFor(); const q = await p.locator(".step h2").innerText(); await btn(p, "Stop").click();
    // A dog tag: the same person is not entered twice.
    await btn(p, "Card").click(); await p.locator(".who").click(); await btn(p, "Scan").click(); await p.locator(".viewer.id .frame").waitFor(); await shot("5-camera"); await p.getByLabel("Use a saved picture").setInputFiles(TAG); await p.getByText("The AI is reading it too").waitFor(); await p.waitForFunction(() => [...document.querySelectorAll(".field.unsure")].length === 1); await shot("6-read"); assert.equal(await p.getByLabel(/^Last name/).inputValue(), "TEST-ADAMS"); await btn(p, "Put this name on C1").click(); await p.locator(".who", { hasText: "TEST-ADAMS" }).waitFor();
    await btn(p, "New casualty").click(); await p.locator(".who", { hasText: "Add identity" }).waitFor(); await p.locator(".who").click(); await btn(p, "Scan").click(); await p.getByLabel("Use a saved picture").setInputFiles(TAG); await p.getByText("Already on this phone").waitFor(); await shot("7-match"); await p.locator(".record").first().click(); await p.locator(".who", { hasText: "C1" }).waitFor();
    // Find a record.
    await btn(p, "Find a record").click(); const box = p.getByRole("searchbox"); assert.equal(await p.locator(".record").count(), 2); await shot("8-find"); for (const [t, n] of [["adams", 1], ["9999900001", 1], ["urgent", 1], ["zebra", 0], ["unidentified", 1]]) { await box.fill(t); await p.waitForTimeout(60); assert.equal(await p.locator(".record").count(), n, t); } await btn(p, "Close").first().click();
    await btn(p, "Menu").click(); await btn(p, "Settings", false).click(); await btn(p, "AI").click(); await p.getByText("Use the AI").waitFor(); await shot("9-settings");
    assert.deepEqual(p.errors, []); await p.context().close(); console.log(`ok  ${name} ${theme}`);
  }
  console.log("PASS");
} catch (e) { console.log("FAIL", at, e.message.slice(0, 900)); process.exitCode = 1; } finally { await b.close(); s.close(); process.exit(); }
