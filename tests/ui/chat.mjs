// Walks one casualty from the first question to the last, by touch, and asks Chat a few things.
// trunk build --release (in ui/), then: PW_HOME=... node tests/ui/chat.mjs [screenshot dir]
import assert from "node:assert"; import { serve, launch, open, setup } from "./lib.mjs";
const out = process.argv[2], [s, url] = await serve(), b = await launch(); const btn = (p, name, exact = true) => p.getByRole("button", { name, exact });
try {
  for (const [w, h, name] of [[390, 844, "phone"], [320, 568, "small"], [844, 390, "wide"]]) for (const theme of name === "phone" ? ["light", "dark"] : ["light"]) {
    const p = await open(b, url, w, h, { colorScheme: theme }); p.setDefaultTimeout(6000); const shot = async m => out && p.screenshot({ path: `${out}/${name}-${theme}-${m}.png` });
    await setup(p); await btn(p, "Start a casualty").click(); await btn(p, "Chat").click(); await btn(p, /^Walk me through/).waitFor(); await shot("1-chat");
    // Nothing may run off the side.
    const fits = async m => { const o = await p.evaluate(() => [...document.querySelectorAll(".chat *, .bar *")].filter(e => { const r = e.getBoundingClientRect(); return r.width && (r.right > innerWidth + 1 || r.left < -1); }).map(e => e.className || e.tagName)); assert.deepEqual(o, [], `${name} ${m} runs off the side`); };
    await fits("chat"); const say = async t => { await p.getByLabel("Ask about this casualty or TCCC").fill(t); await btn(p, "Ask").click(); };
    await btn(p, /^Walk me through/).click(); await p.getByRole("heading", { name: "Are you still under fire?" }).waitFor(); await fits("first step"); await shot("2-first");
    const a = { "Is there heavy bleeding?": "Yes", "Where is it bleeding?": "Left leg", "Has the bleeding stopped?": "Yes, stopped", "Talk to them. How do they respond?": "Awake and talking", "Feel for a pulse at the wrist.": "Strong", "What hurt them?": "Gunshot", "Is the airway clear?": "Clear", "Is there a hole in the chest?": "Right side", "How bad is the pain, 0 to 10?": "7", "Count the pulse. How many in a minute?": ["1", "1", "8", "Save"], "How fast do they need to leave?": "Priority" };
    // The way on must be in sight without scrolling.
    const inSight = async t => { const o = await p.evaluate(() => { const f = document.querySelector(".walk-foot").getBoundingClientRect(); return [...document.querySelectorAll(".answers:not(.many) button, .step h2, .digits .save")].filter(e => { const r = e.getBoundingClientRect(); return r.bottom > f.top + 1 || r.top < 0; }).map(e => e.innerText); }); if (o.length) hidden.add(`${t}: ${o}`); }, hidden = new Set();
    const seen = []; let n = 0;
    for (; n < 90; n++) {
      const t = await p.locator(".step h2").innerText(); if (t === "That is everything for now.") break; seen.push(t); await inSight(t);
      if (["Where is it bleeding?", "Put a tourniquet on the left leg.", "Put the oxygen clip on a finger. What does it read?", "How bad is the pain, 0 to 10?"].includes(t)) { await shot("3-" + seen.length); await fits(t); }
      const names = await p.locator(".answers button").allInnerTexts(); const want = a[t] ?? ["No", "Done", "Keep going", "No clip", "None", "Skip", "No more"].find(x => names.includes(x)) ?? names[0];
      if (t === "How fast do they need to leave?") assert.match(await p.locator(".walk").innerText(), /The card points to (Urgent|Priority): (?!bleeding not)/);
      for (const k of [want].flat()) await p.locator(".walk").getByRole("button", { name: k, exact: true }).click();
      await p.waitForFunction(([t, n]) => document.querySelector(".step h2")?.innerText !== t || document.querySelectorAll(".walk .steps").length === n, [t, 0]).catch(() => { throw new Error(`stuck at ${t}`); });
    }
    assert(n < 60, `${n} steps`); if (hidden.size) console.log(`    ${name}: out of sight\n      ` + [...hidden].join("\n      ")); if (name === "phone") assert.equal(hidden.size, 0); await shot("4-end"); assert.equal(await p.locator(".step.done").count(), 1);
    await btn(p, "Stop").click(); await btn(p, /^Carry on the walk/).waitFor(); await say("How long has the tourniquet been on?"); await p.getByText(/left leg, on since/).waitFor(); await say("When can the tourniquet come off?"); await p.locator(".told.quoted").waitFor(); await say("How do I pack a wound?"); await p.locator(".which button").nth(1).waitFor(); await p.waitForTimeout(400); await shot("5-which"); await say("two"); await p.getByText("at least 3 minutes of direct pressure").waitFor(); await say("How do I pack a wound?"); await p.locator(".which button").first().click(); await p.getByText("DO NOT pack").waitFor(); await say("Who won the Super Bowl?"); await p.getByText("That is not in the TCCC guidelines or on this card.").waitFor(); await p.waitForTimeout(300); await shot("5-answers"); await fits("answers");
    await btn(p, "Card").click(); const front = await p.locator(".pane-main").innerText(); assert.match(front, /left leg|L Leg/i); await shot("6-card"); assert.deepEqual(p.errors, []); await p.context().close(); console.log(`ok  ${name} ${theme}: ${n} steps`);
  }
  console.log("PASS");
} catch (e) { console.log("FAIL", e.message.slice(0, 900)); process.exitCode = 1; } finally { await b.close(); s.close(); process.exit(); }
