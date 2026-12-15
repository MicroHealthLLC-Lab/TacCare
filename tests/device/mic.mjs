// Speaks into the phone's microphone and checks what reaches the card.
// SERIAL=emulator-5584 SAY="<command that plays a wav into the microphone>" PW_HOME=... node tests/device/mic.mjs <dir of wav> <lines.txt> [screenshot dir]
// The wav files are NN-0.wav, one for each line. Erases the app's data.
import { execFileSync, spawn } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android, setup } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", [, , wavs, lines, out] = process.argv; const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(), wait = ms => new Promise(r => setTimeout(r, ms));
const say = f => new Promise(ok => spawn("sh", ["-c", `${process.env.SAY} "${f}"`], { stdio: ["ignore", "ignore", "inherit"] }).on("exit", ok));
adb("shell", "pm", "clear", APP); adb("shell", "pm", "grant", APP, "android.permission.RECORD_AUDIO"); adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(5000);
const dev = (await android.devices()).find(d => d.serial() === S), p = await (await dev.webView({ pkg: APP }, { timeout: 20000 })).page(); p.setDefaultTimeout(15000); let n = 0, ok = 0, t = 0;
const shot = async m => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${m}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
try {
  // A text box first: the name on the first screen.
  await setup(p); const list = fs.readFileSync(lines, "utf8").split("\n").filter(l => l.trim());
  for (const [i, line] of list.entries()) {
    await p.locator("[aria-label='Next casualty'], [aria-label^='New casualty']").first().or(p.getByRole("button", { name: "Start a casualty" })).first().click(); await p.locator(".band").waitFor(); await wait(300);
    const mic = p.locator(".mic"); await mic.dispatchEvent("pointerdown"); await p.locator(".mic.live").waitFor(); await wait(250); await say(`${wavs}/${String(i).padStart(2, "0")}-0.wav`); await wait(500); const t0 = Date.now(); await mic.dispatchEvent("pointerup"); await p.locator(".mic.busy").waitFor(); await p.locator(".mic:not(.busy):not(.live)").waitFor({ timeout: 30000 }); t += Date.now() - t0; await wait(250);
    const heard = await p.locator(".heard").count() ? (await p.locator(".heard").textContent()).trim() : "", unclear = await p.locator(".unclear").count(), got = await p.locator(".unsure-row .main").allInnerTexts(); n++; if (got.length) ok++;
    console.log(`${line}\n    heard: ${heard || (unclear ? "(not clear) " + await p.locator(".unclear p").first().innerText() : "(nothing)")}\n    card:  ${got.map(g => g.replace(/\s+/g, " ")).join(" | ") || "-"}`); if (i === 0) await shot("m1"); if (unclear) await shot("m2-unclear");
  }
  console.log(`${ok}/${n} filled the card, ${Math.round(t / n)} ms from letting go`);
} catch (e) { await shot("fail"); console.log("FAIL", e.message.slice(0, 500)); process.exitCode = 1; } finally { await dev.close().catch(() => {}); process.exit(); }
