// Helpers for tests that press the emulator's own buttons and fingerprint reader.
import { execFileSync } from "node:child_process"; import assert from "node:assert";
export const S = process.env.SERIAL, APP = "com.microhealth.taccare"; export const adb = (...a) => execFileSync("adb", ["-s", S, ...a]).toString(); export const wait = ms => new Promise(r => setTimeout(r, ms));
export const ui = () => { adb("shell", "uiautomator dump /sdcard/u.xml >/dev/null 2>&1 || true"); return adb("shell", "cat /sdcard/u.xml 2>/dev/null || true"); };
export const press = re => { const n = [...ui().matchAll(/<node [^>]*>/g)].map(m => m[0]).find(n => re.test((n.match(/ text="([^"]*)"/) || [])[1] || "")); if (!n) return false; const [, a, b, c, d] = n.match(/bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/).map(Number); adb("shell", "input", "tap", `${(a + c) >> 1}`, `${(b + d) >> 1}`); return true; };
export const prints = () => /"count":[1-9]/.test(adb("shell", "dumpsys", "fingerprint"));
export async function enroll() {
  adb("shell", "locksettings", "set-pin", "1111"); adb("shell", "am", "start", "-a", "android.settings.FINGERPRINT_ENROLL"); await wait(2500);
  for (let i = 0; i < 40 && !prints(); i++) { if (/EditText/.test(ui())) { adb("shell", "input", "text", "1111"); adb("shell", "input", "keyevent", "ENTER"); } else press(/^(More|I agree|Agree|Next|Start|Continue)$/i); adb("emu", "finger", "touch", "1"); await wait(500); adb("emu", "finger", "remove"); await wait(500); }
  assert(prints(), "could not add a fingerprint to the emulator"); adb("shell", "input", "keyevent", "HOME"); await wait(600);
}
export const touch = async (n = "1") => { adb("emu", "finger", "touch", n); await wait(400); adb("emu", "finger", "remove"); };
