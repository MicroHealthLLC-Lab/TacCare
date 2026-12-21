# TacCare

[![License: Apache 2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)

**Created by [MicroHealth LLC](https://microhealthllc.com).**

TacCare is an offline-first app for recording casualty care under Tactical Combat Casualty Care (TCCC), on Android and iPhone. Its main screen is a live **DD Form 1380 TCCC Card (JUL 2025)**. You can fill it in by tapping the card, tapping a body map, answering guided questions, or speaking. It runs with no network, keeps tourniquet and drug timers, says what TCCC calls for next, and hands the casualty to the next phone over Bluetooth.

> [!WARNING]
> **In development. Training use only.** No clinician has reviewed the pick lists, timers, next steps or dictation vocabulary. Do not use TacCare on real patients, and use made-up patients in anything you share.

## What it is for

The paper DD 1380 card gets lost, soaked or written in a hurry, and nobody is watching the tourniquet clock. TacCare is meant for the medic, corpsman or combat lifesaver at the point of injury:

- **Write it down fast.** One tap records a tourniquet, with the time. Saying "tourniquet right leg fourteen thirty-two" does the same.
- **Keep the clock.** Tourniquet, TXA and pain-medicine timers stay on top of every screen.
- **Know what comes next.** A line under the casualty's name gives the next TCCC step, and the reason for it.
- **Pass it on.** The record moves to the next phone, or goes out as a MIST report, PDF, printed card, or FHIR R4 record for the hospital's system.
- **Work with no signal.** Everything, dictation included, runs on the phone. Records are encrypted, and the phone can be wiped in one move.

## Try it

**In a browser, no phone needed.** The screens run with built-in demo data held in memory. Nothing is saved, and a reload starts over. The demo stands in for what only a phone can do, such as hand-off, hardware keys, on-device dictation and AI.

```
docker compose up --build
```

Then open http://localhost:8471 and narrow the window to phone width, or use your browser's phone view. The first build takes several minutes.

**On an Android phone.** You need Android 10 or later, 64-bit, with 6 GB of memory or more. On the phone, download the latest APK from this repository's [Releases](../../releases) page, open it, and allow installs from that source when asked.

There is no iPhone download yet, because it needs an Apple developer team to sign it. The iPhone app is built and opened on Apple's simulator on every push.

## How to use it

### 1. Set up and start a casualty

<img src="docs/screenshots/1-home.png" width="260" align="right" alt="Home screen with Start a casualty">

The first time you open TacCare it asks four things:

1. **Who you are.** Name, last 4, role, service and unit, which go on every card you fill in. **Scan my ID or dog tags** fills in what it can.
2. **A 6-digit PIN.** The PIN always opens the app, even when gloves or blood stop the fingerprint reader.
3. **A second PIN, optional.** It is for use under force: it erases everything and opens an empty app. Tap **Skip** to leave it out.
4. **Face or fingerprint**, or **PIN only**.

On the home screen, tap **Start a casualty**. You can also **Scan an ID card or dog tag**, which starts a record or opens the one already on the phone, or **Receive a casualty** from another phone. Load a **Unit roster** (Excel or CSV) and adding a name takes one tap. [docs/roster](docs/roster) has the layout to ask units for.

<br clear="right">

### 2. Record care on the card

<img src="docs/screenshots/2-card.png" width="260" align="right" alt="The DD 1380 card with a right leg tourniquet running">

The **Card** tab is the DD 1380 itself, in three parts: **Front**, **Treatments** and **Notes**.

- **Tourniquets:** tap a limb box (R Arm, L Arm, R Leg, L Leg). It turns red, records the time, and starts the clock.
- **Injuries:** tap the body figure where the wound is, and pick the kind of wound.
- Every entry shows a bar with **Undo**, and **-1 / -5 / -10 min** for care that happened before you wrote it down.
- The blue band at the top shows the casualty number, the running timers and what is still missing (*TXA: injury time?*). Tap **Add identity** to put a name on the casualty.
- **Body** is a larger body map with the MARCH PAWS steps under it: Bleed, Airway, Resp, Circ, Warm, Pain, Abx, Wound, Splint.

`+` at the top starts another casualty. Each one gets a chip (C1, C2 ...) at the top left: tap a chip to switch to that casualty. The **four-square button** opens the **Under fire screen**, which has four big tourniquet buttons you can hit with one hand without reading. In Care Under Fire, one tap there records a tourniquet and its time.

<br clear="right">

### 3. Or say it

<img src="docs/screenshots/3-talk.png" width="260" align="right" alt="Dictation turned into card entries waiting to be confirmed">

Hold the **microphone** button at the bottom right and talk, the way you would to the next medic:

> "Gunshot wound right thigh, tourniquet right leg fourteen thirty-two, ketamine fifty IN, pulse one-twenty, he's responding to voice"

**Talk** shows what it heard and where each piece went. Spoken entries are **yellow until you confirm them**: tap **x** to drop a wrong one, or **Confirm all**. Anything without a box on the card goes to **Notes**. Dictation runs on the phone with no network. Hold the phone close.

The **camera** button photographs a wound. With the optional AI, it also describes the photo and suggests entries, which also wait for you to confirm them.

<br clear="right">

### 4. See what to do next

<img src="docs/screenshots/4-next.png" width="260" align="right" alt="What to do next list with TCCC references">

Tap the flagged line under the casualty's name to see **What to do next**. Each step gives its reason and the TCCC guideline section it comes from. Tap the green button to record it as done, or **Not now**. TacCare also suggests an evacuation category (Urgent, Priority, Routine) with its reason, and **Set Urgent** writes it on the card.

These come from written rules, not from the AI.

<br clear="right">

### 5. Ask Chat, or be walked through it

<img src="docs/screenshots/5-chat.png" width="260" align="right" alt="Chat answering how long the tourniquet has been on">

**Chat** always belongs to the casualty on screen. Ask in plain words, such as "How long has the tourniquet been on?" or "How do I pack a wound?". It answers only from this card and from the TCCC Guidelines of 1 May 2026, which ship inside the app. Each answer says where it came from. Anything else gets *"That is not in the TCCC guidelines or on this card."*

**Walk me through** asks one question at a time ("Are you still under fire?", "Is there heavy bleeding?"), says what to do, and fills in the card as you answer. Tap an answer or say it. Tap the line at the top of Chat to choose how it listens: the microphone button, hands-free, or "Hey TacCare".

What was tested and what was not: [docs/CHAT.md](docs/CHAT.md).

<br clear="right">

### 6. Hand the casualty on

<img src="docs/screenshots/6-handoff.png" width="260" align="right" alt="Hand off screen with a QR code and a 6-digit code">

Open **Menu** (the three lines at the top right), then **Hand off**.

- **Phone:** on the other phone, tap **Receive a casualty** and scan the code. If it cannot scan, pick the phone in the list and type the 6 digits. Records and photos go over Bluetooth, encrypted, with no network, and care added later comes back the same way. The radio is on only while this screen is open. Android phones can also be held back to back.
- **MIST:** the spoken handover report, ready to read over the radio.
- **Paper / PDF:** a filled-in DD 1380 layout, marked CUI, to print or send.
- **QR only:** for when Bluetooth must stay off. The other phone taps **Receive a casualty** and points its camera at the screen. Photos are not included, and anyone who can see the code can read it.

Phone hand-off has been tested between two Android emulators. It has not yet been tested on real phones, and the iPhone side has only been compiled, because the simulator has no Bluetooth.

<br clear="right">

### Other things to know

- **Find a record** (in the Menu, and as a magnifier at the top once there is more than one casualty) searches every casualty on the phone by name, number, unit, injury or treatment.
- **The optional AI** (Gemma 4 E2B) is one 2.5 GB download over Wi-Fi: Menu, Settings, AI. It describes photos, reads ID cards and dog tags, finds what matters in notes, understands unclear questions and sorts out roster columns. Everything else works without it.
- **Display:** light, dark, blackout, or match the phone, in Settings, Display.
- **Security:** records are encrypted on the phone with hardware-bound keys. The face or fingerprint switch is on the home screen, the lock screen, and in Settings, Security. **Emergency wipe** in Settings, Security erases every record, photo, roster and sign-in at once, and works from the lock screen too. Screenshots are blocked on purpose.
- **Sync:** records go up to a FHIR R4 server when there is a network, such as HAPI FHIR or Blaze. Nothing waits for it.
- The built-in list of units is a starter list, not an official source.

## For developers

| Part | What it does |
|---|---|
| `crates/core` | Record model, card, timers, roster parser, dictation parser, ID reader, MIST and QR handoff, FHIR mapping. No I/O; runs on the phone, in WebAssembly and in tests. |
| `crates/link` | Encrypted hand-off between two phones: one-time code or QR key, records and photos both ways. Moves over whatever byte channel the phone gives it. |
| `crates/store` | Encrypted storage: PIN and hardware-bound keys, locked capture, offload, emergency wipe. |
| `crates/speech` | On-device dictation with OpenAI whisper-tiny. |
| `crates/guide` | Finds the TCCC guideline passage for a question, on the phone. |
| `crates/sync` | FHIR R4 sync, up and down. Tested against HAPI FHIR and Blaze. SimplR needs a change first: see `docs/SIMPLR.md`. |
| `ui` | The screens (Leptos, compiled to WebAssembly). |
| `plugin` | What only the phone can do: hardware keys, biometrics, text and barcode recognition, sharing. Kotlin and Swift. |
| `src-tauri` | The app: joins the screens, the store and the phone. |
| `docs` | Requirements, clinical content, model choices, and the roster layout to ask units for. |

### Test

```
cargo test --workspace
(cd ui && trunk build --release) && PW_HOME=<dir with playwright> node tests/ui/flow.mjs
SERIAL=<adb serial> PW_HOME=<dir with playwright> node tests/device/smoke.mjs   # debug build; erases the app's data
```

The screenshots above come from `PW_HOME=<dir with playwright> node tests/ui/readme-shots.mjs`, after `trunk build --release` in `ui/`.

### Build for Android

Needs the Android SDK, NDK 27, JDK 17 or later, Rust, `trunk` 0.22 and `tauri-cli` 2.13, with `ANDROID_HOME`, `NDK_HOME` and `JAVA_HOME` set.

```
scripts/build-android.sh release aarch64   # phones
scripts/build-android.sh debug x86_64      # emulator, can be driven by the device test
```

Without `ANDROID_KEYSTORE_PATH`, a local release build is signed with the debug key and is never published.

### Releases

Every push to `main` publishes a release with the APK. The version is one above the highest tag. To start a new minor version, change `version` in `src-tauri/tauri.conf.json`.

| Repository secrets | Result |
|---|---|
| `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD` all set | `TacCare-<version>-android.apk`, which installs over the last one and keeps its records, and an `.aab` for the Play Store |
| Any missing | `TacCare-<version>-android-test.apk`, signed with a key made for that run. Each new one needs the old one uninstalled, which erases its records |

`scripts/check-apk.sh` refuses to publish an APK that is debuggable, signed with the debug key, the wrong version, or asks for permissions TacCare does not need.

### Design rules

- The record is an append-only list of entries. A correction voids the old entry and adds a new one.
- Nothing waits for a network.
- Missing or doubtful values are left blank and flagged. The app never guesses a side, a blood type or a dose.
- Speech and photo entries are marked unconfirmed until a person accepts them. Unconfirmed dictation reaches an EHR labeled as unconfirmed; photo suggestions stay on the phone until accepted.

## Security

Please report vulnerabilities privately, as described in [SECURITY.md](SECURITY.md). Do not open a public issue, and never put real patient data in one.

## License and credit

TacCare was created by **MicroHealth LLC**. Copyright 2025-2026 MicroHealth LLC.

It is licensed under the [Apache License, Version 2.0](LICENSE). You may use, change and share it, including commercially. If you redistribute TacCare or a work based on it, you must keep the [NOTICE](NOTICE) file and its credit to MicroHealth LLC, and say which files you changed. Third-party parts and their licenses are listed in [NOTICE](NOTICE).
