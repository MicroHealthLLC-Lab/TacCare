// Walks a casualty through hands-free: waits until the phone listens, speaks the answer, checks the next step and the card.
// SERIAL=emulator-5584 SAY="<command that plays a wav into the microphone>" PW_HOME=... node tests/device/walk.mjs <dir of wav named by key> [screenshot dir]
// Erases the app's data.
import { execFileSync, spawn } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android, setup } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", [, , wavs, out] = process.argv, adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(), wait = ms => new Promise(r => setTimeout(r, ms));
const say = k => new Promise(ok => spawn("sh", ["-c", `${process.env.SAY} "${wavs}/${k}.wav"`], { stdio: ["ignore", "ignore", "inherit"] }).on("exit", ok));
adb("shell", "pm", "clear", APP); adb("shell", "pm", "grant", APP, "android.permission.RECORD_AUDIO"); adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(5000);
const dev = (await android.devices()).find(d => d.serial() === S), p = await (await dev.webView({ pkg: APP }, { timeout: 20000 })).page(); p.setDefaultTimeout(20000); const btn = (n, exact = true) => p.getByRole("button", { name: n, exact });
const shot = async m => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${m}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const listens = () => p.locator(".ear.live").waitFor({ timeout: 40000 }), title = () => p.locator(".step h2").innerText();
// The first tap stops the voice, the next one opens the choices.
const ear = async () => { await btn("How TacCare listens").click(); await wait(400); if (!await p.locator(".choice").count()) await btn("How TacCare listens").click(); };
try {
  await setup(p); await btn("Start a casualty").click(); await btn("Chat").click();
  // Questions by text: what the phone's own search answers, and how fast.
  for (const [q, want] of [["How long can a tourniquet stay on before I try to take it off?", /2 hours|tourniquet/i], ["Can I give ketamine for pain?", /ketamine/i], ["How do I pack a wound?", /pack|dressings/i], ["How much ibuprofen do I give?", null], ["Who won the Super Bowl?", null], ["What has been done so far?", /./]]) {
    const n = await p.locator(".told:not(.wait)").count(), t0 = Date.now(); await p.getByLabel("Ask about this casualty or TCCC").fill(q); await btn("Ask").click(); await p.waitForFunction(n => document.querySelectorAll(".told:not(.wait)").length > n, n); const ms = Date.now() - t0;
    const last = p.locator(".told").last(), text = (await last.innerText()).replace(/\s+/g, " "), kind = await last.getAttribute("class"); console.log(`${q}\n    ${ms} ms  [${kind}] ${text.slice(0, 230)}`);
    if (want) assert.match(text, want); else assert(!/quoted|which/.test(kind), "must not be answered");
  }
  await shot("w0-chat"); await ear(); await btn(/^Hands-free/).click(); await btn(/^Walk me through/).click();
  const a = { "Are you still under fire?": "no", "Is there heavy bleeding?": "yes", "Where is it bleeding?": "leftleg", "Has the bleeding stopped?": "stopped", "Talk to them. How do they respond?": "awake", "Feel for a pulse at the wrist.": "strong", "What hurt them?": "gunshot", "Is the airway clear?": "clear", "How bad is the pain, 0 to 10?": "seven", "Put the oxygen clip on a finger. What does it read?": "ninetyfour", "Count the pulse. How many in a minute?": "pulse" };
  let n = 0, first = 0, tapped = 0, tries = 0; const gaps = [];
  for (; n < 70; n++) {
    const t = await title(); if (t === "That is everything for now.") break; let moved = false; const names = await p.locator(".answers button").allInnerTexts();
    const k = a[t] ?? (names.includes("Done") ? "done" : names.includes("Keep going") ? "keepgoing" : names.includes("No") ? "no" : names.includes("No more") ? "nomore" : names.includes("None") ? "none" : names.includes("Skip") ? "skip" : null);
    for (let i = 0; k && i < 2 && !moved; i++) {
      await listens(); await wait(150); tries++; await say(k); const t0 = Date.now(); moved = await p.waitForFunction(t => document.querySelector(".step h2")?.innerText !== t, t, { timeout: 9000 }).then(() => true, () => false);
      if (moved) { gaps.push(Date.now() - t0); if (!i) first++; } else console.log(`    not taken (${k}) at: ${t}  note: ${await p.locator(".walk-note").innerText()}`);
    }
    if (n === 3) await shot("w1-step"); if (!moved) { tapped++; console.log(`    tapped at: ${t} [${names}]`); await p.locator(".answers button").first().click(); await p.waitForFunction(t => document.querySelector(".step h2")?.innerText !== t, t); }
    else console.log(`${t}  <- ${k}  (${(await p.locator(".walk-note").innerText()).replace("I heard: ", "")})`);
  }
  gaps.sort((a, b) => a - b); console.log(`${n} steps, ${first} taken the first time, ${tapped} tapped. From the end of the clip to the next step: middle ${gaps[gaps.length >> 1]} ms, slowest ${gaps.at(-1)} ms`); await shot("w2-end");
  assert.equal(await p.locator(".step.done").count(), 1); await btn("Stop").click();
  // Asleep until called.
  await ear(); await btn(/^When I say/).click(); await p.locator(".ear.asleep").waitFor({ timeout: 45000 }); await wait(400); const had = await p.locator(".mine").count();
  await say("question"); await wait(6000); assert.equal(await p.locator(".mine").count(), had, "answered while asleep"); console.log("asleep: an ordinary question is ignored");
  await p.locator(".ear.asleep").waitFor({ timeout: 45000 }); await wait(400); await say("hey"); await p.waitForFunction(h => document.querySelectorAll(".mine").length > h, had, { timeout: 15000 }); console.log("woken: " + await p.locator(".mine").last().innerText()); await p.waitForTimeout(800); await shot("w3-woken");
  await btn("Card").click(); await wait(400); const card = (await p.locator(".pane-main").innerText()).replace(/\s+/g, " "); console.log("card: " + card.slice(0, 600)); await shot("w4-card"); console.log("PASS");
} catch (e) { await shot("fail"); console.log("FAIL", e.message.slice(0, 600)); process.exitCode = 1; } finally { await dev.close().catch(() => {}); process.exit(); }
