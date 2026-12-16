// Serves dist/ and opens the app in a browser, where it runs on its in-memory backend.
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module";
const require = createRequire(process.env.PW_HOME ? process.env.PW_HOME + "/" : import.meta.url);
export const { chromium, _android: android } = require("playwright");
const DIST = path.resolve(import.meta.dirname, "../../dist");
const T = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".woff2": "font/woff2" };
export async function serve() {
  const s = http.createServer((q, r) => { const p = path.join(DIST, q.url.split("?")[0] === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0])); if (!p.startsWith(DIST) || !fs.existsSync(p)) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": T[path.extname(p)] || "application/octet-stream" }); fs.createReadStream(p).pipe(r); });
  await new Promise(ok => s.listen(0, "127.0.0.1", ok)); return [s, `http://127.0.0.1:${s.address().port}/`];
}
export async function launch() { return chromium.launch({ args: ["--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream"] }); }
export async function open(browser, url, w = 390, h = 844, opts = {}) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: 2, hasTouch: true, permissions: ["camera", "microphone"], ...opts });
  const page = await ctx.newPage(); page.errors = [];
  page.on("pageerror", e => page.errors.push(String(e))); page.on("console", m => { if (m.type() === "error") page.errors.push(m.text()); });
  await page.goto(url); return page;
}
export async function pin(page, p = "271828") { for (const d of p) await page.locator(".pin .keys button", { hasText: new RegExp(`^${d}$`) }).click(); }
export async function choose(page, field, option, search) { await page.locator(".pick", { hasText: "" }).and(page.getByRole("button", { name: new RegExp(`^${field}:`) })).click(); if (search) await page.locator(".find input").fill(search); await page.locator(".picker").getByRole("option", { name: option, exact: false }).first().click(); }
export async function setup(page) {
  await page.getByLabel("Your name").fill("TEST, MEDIC"); await page.getByLabel("Last 4").fill("0001"); await choose(page, "Role", "Medic"); await page.getByRole("button", { name: "Next" }).click();
  await pin(page); await pin(page); await page.getByRole("button", { name: "Skip" }).click(); await page.getByRole("button", { name: /Open TacCare|PIN only/ }).click(); await page.getByRole("button", { name: "Start a casualty" }).waitFor();
}
