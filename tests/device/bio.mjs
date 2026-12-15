// Face or fingerprint turned on after setup, from each place that offers it.
// SERIAL=emulator-5584 PW_HOME=... node tests/device/bio.mjs [screenshot dir]. Emulator only; erases the app's data.
import fs from "node:fs"; import assert from "node:assert"; import { android, setup, pin } from "../ui/lib.mjs"; import { S, APP, adb, wait, enroll, prints, touch } from "./emu.mjs";
const out = process.argv[2], step = m => console.log("ok  " + m); let dev, p;
async function start() { if (dev) await dev.close().catch(() => {}); adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(3500); dev = (await android.devices()).find(d => d.serial() === S); p = await (await dev.webView({ pkg: APP }, { timeout: 20000 })).page(); p.setDefaultTimeout(12000); }
const again = async () => { adb("shell", "am", "force-stop", APP); await wait(800); await start(); };
const shot = async n => { if (out) { const c = await p.context().newCDPSession(p); fs.writeFileSync(`${out}/${n}.png`, Buffer.from((await c.send("Page.captureScreenshot")).data, "base64")); } };
const row = () => p.locator(".bio-row"), home = () => p.getByRole("button", { name: "Start a casualty" });
try {
  assert(!prints(), "remove the emulator's fingerprint first"); adb("shell", "pm", "clear", APP); await start(); await setup(p); await home().waitFor();
  await row().getByText("Add a fingerprint or face").waitFor(); await shot("b1-none"); await row().click(); await wait(2500);
  assert.match(adb("shell", "dumpsys activity activities | grep topResumedActivity"), /settings/i); step("no fingerprint yet: the home screen says so and opens the phone's settings");
  adb("shell", "input", "keyevent", "HOME"); await enroll(); adb("shell", "am", "start", "-n", `${APP}/.MainActivity`); await wait(1200);
  // The phone's settings are still on top of TacCare. Go back, as a person would.
  for (let i = 0; i < 5 && !/taccare/.test(adb("shell", "dumpsys activity activities | grep topResumedActivity")); i++) { adb("shell", "input", "keyevent", "BACK"); await wait(900); }
  await row().getByText("without typing the PIN").waitFor(); step("back from settings, it is offered without a restart");
  await row().click(); await wait(1500); await touch(); await row().waitFor({ state: "detached" }); step("turned on from the home screen");
  await again(); await wait(1000); await touch(); await home().waitFor(); step("opens with the fingerprint");
  await p.getByRole("button", { name: "Menu" }).click(); await p.locator(".sheet").getByRole("button", { name: /^Settings/ }).click(); await p.getByRole("button", { name: "Security", exact: true }).click(); await p.locator(".sheet .bio-row.on").waitFor(); await shot("b2-settings"); await p.locator(".sheet .bio-row").click(); await p.locator(".sheet .bio-row:not(.on)").waitFor(); step("turned off in settings");
  await again(); const set = p.getByRole("button", { name: "Set up face or fingerprint" }); await set.waitFor(); await shot("b3-lock"); await set.click(); await pin(p); await wait(1500); await touch(); await home().waitFor(); assert.equal(await row().count(), 0); step("turned on from the lock screen with one PIN");
  await again(); await wait(1000); await touch(); await home().waitFor(); step("opens with the fingerprint again");
  await again(); await wait(1000); await touch("9"); await wait(1200); assert.equal(await home().count(), 0); step("a stranger's finger does not open it");
  console.log("PASS");
} catch (e) { if (p) await shot("fail").catch(() => {}); console.log("FAIL", e.message.slice(0, 600)); process.exitCode = 1; } finally { adb("shell", "input", "keyevent", "HOME"); try { adb("shell", "locksettings", "clear", "--old", "1111"); } catch {} if (dev) await dev.close().catch(() => {}); process.exit(); }
