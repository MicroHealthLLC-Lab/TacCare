# TacCare

Offline-first casualty documentation for Tactical Combat Casualty Care, on iPhone and Android. The default screen is a live DD Form 1380 (JUL 2025). Care can be recorded by tapping the card, a body map or a guided checklist, or by speaking.

**Status: in development.** The clinical pick lists, timers and dictation vocabulary have not been reviewed by a clinician. Do not use this on real patients.

| Part | What it does |
|---|---|
| `crates/core` | Record model, card, timers, roster parser, dictation parser, ID reader, MIST and QR handoff, FHIR mapping. No I/O; runs on the phone, in WebAssembly and in tests. |
| `crates/store` | Encrypted storage: PIN and hardware-bound keys, locked capture, offload, emergency wipe. |
| `docs` | Requirements, clinical content, model choices, and the roster layout to ask units for. |

## Test

```
cargo test --workspace
```

## Design rules

- The record is an append-only list of entries. A correction voids the old entry and adds a new one.
- Nothing waits for a network.
- Missing or doubtful values are left blank and flagged. The app never guesses a side, a blood type or a dose.
- Speech and photo entries are marked unconfirmed until a person accepts them. Unconfirmed dictation reaches an EHR labeled as unconfirmed; photo suggestions stay on the phone until accepted.
