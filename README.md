# TacCare

Offline-first casualty documentation for Tactical Combat Casualty Care, on iPhone and Android. The default screen is a live DD Form 1380 (JUL 2025). Care can be recorded by tapping the card, a body map or a guided checklist, or by speaking.

**Status: in development.** The clinical pick lists, timers and dictation vocabulary have not been reviewed by a clinician. Do not use this on real patients.

| Part | What it does |
|---|---|
| `crates/core` | Record model, card, timers, roster parser, dictation parser, ID reader, MIST and QR handoff, FHIR mapping. No I/O; runs on the phone, in WebAssembly and in tests. |
| `crates/link` | Encrypted hand-off between two phones: one-time code or QR key, records and photos both ways. Moves over whatever byte channel the phone gives it. |
| `crates/store` | Encrypted storage: PIN and hardware-bound keys, locked capture, offload, emergency wipe. |
| `crates/speech` | On-device dictation with OpenAI whisper-tiny. |
| `crates/sync` | FHIR R4 sync, up and down. Tested against HAPI FHIR and Blaze. SimplR needs a change first: see `docs/SIMPLR.md`. |
| `ui` | The screens (Leptos, compiled to WebAssembly). |
| `plugin` | What only the phone can do: hardware keys, biometrics, text and barcode recognition, sharing. Kotlin and Swift. |
| `src-tauri` | The app: joins the screens, the store and the phone. |
| `docs` | Requirements, clinical content, model choices, and the roster layout to ask units for. |

## Try it on an Android phone

Android 10 or later, 64-bit, 6 GB of memory or more. Download the APK from this repository's Releases page on the phone, open it, and allow installs from that source when asked. Use made-up patients only.

- Dictation and scanning work at once, with no network. Hold the phone close. What it hears goes on the card and the body; anything with no box on the card goes to the **Notes** tab.
- Open with a face or fingerprint: the switch is on the home screen, on the lock screen, and in Settings, Security. The PIN always works too. Android face unlock counts only on phones where Android rates it as strong.
- Light, dark, blackout, or match the phone: Settings, Display.
- The built-in list of units is a starter list, not an official source. A unit you add is spelled the same way as the rest.
- The AI (Gemma 4 E2B) is one 2.5 GB download over Wi-Fi: Menu, Settings, AI. It describes photos, reads ID cards and dog tags, finds what matters in notes, understands unclear questions and sorts out roster columns. Everything else works without it.
- Screenshots are blocked on purpose.

There is no iPhone download yet: it needs an Apple developer team to sign it. The iPhone app is built and opened on Apple's simulator on every push.

## Hand a casualty to another phone

Menu, **Hand off**. On the other phone, **Receive a casualty**, then scan the code, or pick the phone in the list and type its 6 digits. Records and photos go over Bluetooth, encrypted, with no network, and care added later comes back the same way. The radio is on only while that screen is open. Android phones can also be held back to back.

Tested between two Android emulators. Not yet tested on real phones, and the iPhone side has only been compiled: the simulator has no Bluetooth.

## What to do next

A line under the casualty's name says what TCCC calls for next. Tap it for the whole list, each with its reason and guideline section, and for a suggested evacuation category. One tap records a step as done. These come from written rules, not from the AI, and a clinician has not approved them yet: **training use only.**

**Find a record** (the magnifier at the top) searches every casualty on the phone by name, number, unit, injury or treatment. Scan an ID card or dog tag and TacCare opens that person's record, or starts one.

## Chat and Walk me through

**Chat** is the fourth button at the bottom and always belongs to the casualty on screen. It answers only from that record and from the TCCC Guidelines of 1 May 2026, which ship inside the app. Anything else gets "That is not in the TCCC guidelines or on this card."

**Walk me through** asks one question at a time, says what to do next, and fills in the card. Tap the answer or say it. Tap the line at the top of Chat to choose how it listens: the microphone button, hands-free, or "Hey TacCare".

**The steps have not been checked by a clinician. Training use only.** What was tested and what was not: [docs/CHAT.md](docs/CHAT.md).

## Look around in Docker

The screens run in a browser with built-in demo data held in memory, so no phone is needed. Nothing is saved, and a reload starts over. What only the phone can do (hand-off, hardware keys, on-device dictation and AI) is answered by the demo instead.

```
docker compose up --build
```

Then open http://localhost:8471. The first build takes several minutes.

## Test

```
cargo test --workspace
(cd ui && trunk build --release) && PW_HOME=<dir with playwright> node tests/ui/flow.mjs
SERIAL=<adb serial> PW_HOME=<dir with playwright> node tests/device/smoke.mjs   # debug build; erases the app's data
```

## Build for Android

Needs the Android SDK, NDK 27, JDK 17 or later, Rust, `trunk` 0.22 and `tauri-cli` 2.13, with `ANDROID_HOME`, `NDK_HOME` and `JAVA_HOME` set.

```
scripts/build-android.sh release aarch64   # phones
scripts/build-android.sh debug x86_64      # emulator, can be driven by the device test
```

Without `ANDROID_KEYSTORE_PATH` a local release build is signed with the debug key and is never published.

## Releases

Every push to `main` publishes a release with the APK, the same way TueriTerm and TueriDev do. The version is one above the highest tag; change `version` in `src-tauri/tauri.conf.json` to start a new minor version.

| Repository secrets | Result |
|---|---|
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` all set | `TacCare-<version>-android.apk`, which installs over the last one and keeps its records, and an `.aab` for the Play Store |
| Any missing | `TacCare-<version>-android-test.apk`, signed with a key made for that run. Each new one needs the old one uninstalled, which erases its records |

`scripts/check-apk.sh` refuses to publish an APK that is debuggable, signed with the debug key, the wrong version, or asks for permissions TacCare does not need.

## Design rules

- The record is an append-only list of entries. A correction voids the old entry and adds a new one.
- Nothing waits for a network.
- Missing or doubtful values are left blank and flagged. The app never guesses a side, a blood type or a dose.
- Speech and photo entries are marked unconfirmed until a person accepts them. Unconfirmed dictation reaches an EHR labeled as unconfirmed; photo suggestions stay on the phone until accepted.
