// Takes the screenshots in the README, from the browser build with its built-in demo data.
// trunk build --release (in ui/), then: PW_HOME=<dir with playwright> node tests/ui/readme-shots.mjs [out dir]
// The clock is fixed at 14:45 so the demo dictation's 1432 tourniquet reads 13 minutes, not hours.
import path from "node:path"; import { serve, launch, pin, choose } from "./lib.mjs";
const out = process.argv[2] || path.resolve(import.meta.dirname, "../../docs/screenshots"), [s, url] = await serve(), b = await launch();
const btn = (p, name, exact = false) => p.getByRole("button", { name, exact });
const ctx = await b.newContext({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, timezoneId: "UTC", permissions: ["camera", "microphone"] });
await ctx.clock.install({ time: new Date("2026-12-21T14:45:00Z") });
const p = await ctx.newPage(); p.setDefaultTimeout(8000); const errors = []; p.on("pageerror", e => errors.push(String(e)));
const shot = async n => { await p.waitForTimeout(500); await p.screenshot({ path: `${out}/${n}.png` }); console.log("ok ", n); };
try {
  await p.goto(url);
  await p.getByLabel("Your name").fill("DOE, ALEX"); await p.getByLabel("Last 4").fill("1234"); await choose(p, "Role", "Medic");
  await btn(p, "Next").click(); await pin(p); await pin(p); await btn(p, "Skip").click(); await btn(p, /Open TacCare|PIN only/).click();
  await btn(p, "Start a casualty").waitFor(); await shot("1-home");
  await btn(p, "Start a casualty").click(); await btn(p, "Tourniquet right leg now").click(); await btn(p, "Undo").waitFor(); await p.waitForTimeout(5500); await shot("2-card");
  await btn(p, "Talk", true).click(); const mic = btn(p, /Hold to talk/); await mic.dispatchEvent("pointerdown"); await p.waitForTimeout(800); await mic.dispatchEvent("pointerup");
  await p.locator(".unsure-row").first().waitFor(); await shot("3-talk"); await btn(p, "Confirm all").click();
  await btn(p, "Card", true).click(); await p.locator(".next, [class*=next]").first().click(); await shot("4-next"); await p.locator(".sheet > header .tool").click();
  await btn(p, "Chat", true).click(); await p.getByLabel("Ask about this casualty or TCCC").fill("How long has the tourniquet been on?"); await btn(p, "Ask", true).click();
  await p.getByText(/on since/).waitFor(); await shot("5-chat");
  await btn(p, "Menu").click(); await btn(p, /^Hand off/).click(); await p.locator(".or-code .code").waitFor(); await shot("6-handoff");
  if (errors.length) throw new Error(errors.join("\n"));
} catch (e) { console.log("FAIL", e.message.slice(0, 800)); process.exitCode = 1; } finally { await b.close(); s.close(); }
