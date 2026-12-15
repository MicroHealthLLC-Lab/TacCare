// Asks the photo model about pictures. Put the model on the phone first (see docs/MODELS.md).
// SERIAL=... PW_HOME=... node tests/device/photo.mjs a.jpg b.jpg      Erases the app's data.
import { execFileSync } from "node:child_process"; import fs from "node:fs"; import assert from "node:assert"; import { android, setup } from "../ui/lib.mjs";
const S = process.env.SERIAL, APP = "com.microhealth.taccare", M = "models/gemma-4-E2B-it.litertlm"; const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(); const ROOT = adb("shell", "id -u").trim() === "0", AS = ROOT ? `cd /data/data/${APP} &&` : `run-as ${APP}`; const wait = ms => new Promise(r => setTimeout(r, ms));
const ram = () => { const t = adb("shell", `dumpsys meminfo ${APP} | grep 'TOTAL PSS'`); return Math.round(+t.match(/PSS:\s+(\d+)/)[1] / 1024); };
adb("shell", "pm", "clear", APP); adb("shell", `${AS} sh -c 'mkdir -p models; [ -e ${M} ] || cp /data/local/tmp/g.litertlm ${M}'`); if (ROOT) adb("shell", `cd /data/data/${APP} && chown -R $(stat -c %U:%G .) models && restorecon -R models`);
adb("shell", "am", "start", "-W", "-n", `${APP}/.MainActivity`); await wait(4000);
const dev = (await android.devices()).find(d => d.serial() === S); const p = await (await dev.webView({ pkg: APP }, { timeout: 20000 })).page(); p.setDefaultTimeout(15000);
const call = async (c, a) => { const t = Date.now(); const r = await p.evaluate(([c, a]) => window.__TAURI__.core.invoke(c, a).catch(e => ({ error: e })), [c, a]); return [r, ((Date.now() - t) / 1000).toFixed(1)]; };
await setup(p); await p.getByRole("button", { name: "Start a casualty" }).click(); await p.locator(".card-pages").waitFor(); const [boot] = await call("boot"); await call("prefs_put", { prefs: { ...boot.prefs, photo_ai: false } });
const [[rec]] = await call("casualties"); console.log("models", JSON.stringify((await call("models"))[0]), `app memory ${ram()} MB`);
for (const f of process.argv.slice(2)) {
  const id = crypto.randomUUID(), jpeg = fs.readFileSync(f).toString("base64"); await call("photo_add", { casualty: rec.id, id, jpeg, thumb: jpeg.slice(0, 4000) });
  const before = (await call("casualties"))[0][0].events.length; const [r, s] = await call("describe_photo", { casualty: rec.id, id }); await wait(1200);
  const now = (await call("casualties"))[0][0].events; console.log(`${f.split("/").pop()}: ${s} s, app memory ${ram()} MB ->`, JSON.stringify(r)); now.slice(before).forEach(e => console.log("   ", e.confirmed ? "CONFIRMED" : "suggestion", JSON.stringify(e.body)));
}
await wait(45000); console.log(`45 s later: loaded ${(await call("models"))[0].vision_loaded}, app memory ${ram()} MB`); await dev.close(); process.exit();
