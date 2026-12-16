// Signs up by scanning a made-up dog tag, then a made-up licence barcode side with no name.
// The camera is replaced by a drawing; the phone's own text reader does the reading.
// SERIAL=emulator-5584 PW_HOME=... node tests/device/scanme.mjs [screenshot dir]. Erases the app's data.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", out = process.argv[2], adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(), wait = ms => new Promise(r => setTimeout(r, ms));
adb("shell", "pm", "clear", APP); adb("shell", "pm", "grant", APP, "android.permission.CAMERA"); adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(6000);
const d = (await android.devices()).find(d => d.serial() === S); const p = await (await d.webView({ pkg: APP }, { timeout: 30000 })).page(); p.setDefaultTimeout(25000);
const shot = async m => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${m}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const show = lines => p.evaluate(lines => { const c = document.createElement("canvas"); c.width = 1280; c.height = 960; const g = c.getContext("2d"); const draw = () => { g.fillStyle = "#c9ccd0"; g.fillRect(0, 0, 1280, 960); g.fillStyle = "#15171a"; g.font = "bold 84px monospace"; lines.forEach((l, i) => g.fillText(l, 130, 260 + i * 120)); }; draw(); setInterval(draw, 100); navigator.mediaDevices.getUserMedia = async () => c.captureStream(15); }, lines);
try {
  const scan = p.getByRole("button", { name: /Scan my ID/ }); await scan.waitFor(); await shot("s1-setup");
  await show(["EXAMPLE", "JORDAN A.", "1234567890", "O POS", "NO PREFERENCE"]); await scan.click(); const take = p.getByRole("button", { name: "Take the picture" }); await take.waitFor(); await wait(900); await shot("s2-scan"); await take.click(); await p.locator(".read-note").waitFor(); const t = await p.locator(".read-note").innerText(); await shot("s3-filled");
  const name = await p.getByLabel("Your name").inputValue(); console.log("note:", t, "| name:", name); assert.match(name, /^EXAMPLE, JORDAN/); console.log("PASS");
} catch (e) { await shot("s-fail").catch(() => {}); console.log("FAIL", e.message.slice(0, 500)); process.exitCode = 1; } finally { await d.close().catch(() => {}); process.exit(); }
