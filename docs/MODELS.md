# On-device models

Checked 2026-12-15 against the publishers' own pages.

## 1. Decision

| Job | Use | Licence |
|---|---|---|
| Photo description, findings in notes, unclear chat questions, ID cards and dog tags, roster columns | **Gemma 4 E2B** (Google), about 2.5 GB | Apache 2.0 |
| Speech | **whisper-tiny.en** (OpenAI), 43 MB (`ggml-tiny.en-q8_0`) | Apache 2.0 |
| Speech to fields | Rust parser, no model | Ours |
| Finding the guideline passage for a question | **Snowflake arctic-embed-xs** (Snowflake), 23 MB | Apache 2.0 |
| ID cards, dog tags, printed rosters | Barcode and the phone's own text recognition first, then Gemma if it is there | Part of the phone |

Both models are US-made and neither licence has a revenue limit.

**Why Gemma.** Liquid AI's models, including LFM3-VL-2B, withhold commercial rights from entities with $10 million or more in annual revenue. Of the unrestricted US models reviewed, Gemma 4 E2B has the strongest combination of scene understanding and official iPhone and Android builds. IBM's Granite Vision is aimed at documents. Hugging Face's SmolVLM 500M scored 12.2 on a structured photo test where Gemma scored 84.4.

## 2. What this choice costs

| Consequence | How the design handles it |
|---|---|
| 2.5 GB download | Loaded before the mission over Wi-Fi or by device management, checksum-verified, shown separately from the 2 GB data limit |
| Must run on our minimum phone: 6 GB of memory, 2020 or later. **Unproven.** | Tested first, in Milestone 0. If a phone cannot run it reliably, only AI photo descriptions switch off there. |
| Slower than the small Liquid model | Runs only in the background, after the photo is saved |
| Heat and battery | Pauses when hot, below 20% battery, or when the app is in the background |

**The fast path is unaffected.** Taps, dictation, next steps, barcode scans and record search never wait for Gemma. What each use scored is in [AI.md](AI.md).

## 3. Published Gemma 4 E2B speeds

| Phone | Processor | Reads prompt | Writes | First word | Memory |
|---|---|---|---|---|---|
| Galaxy S26 Ultra | GPU | 3,808 tokens/s | 52 tokens/s | 0.3 s | 676 MB |
| Galaxy S26 Ultra | CPU | 557 tokens/s | 47 tokens/s | 1.8 s | 1,733 MB |
| iPhone 17 Pro | GPU | 2,878 tokens/s | 56 tokens/s | 0.3 s | 1,450 MB |
| iPhone 17 Pro | CPU | 532 tokens/s | 25 tokens/s | 1.9 s | 607 MB |

These are **text only**, on top-end phones, and exclude model load time. No image timing was found for Gemma on a phone, so the 5-second photo target is unproven until Milestone 0.

Why 6 GB is plausible but not certain:

- Published memory use is 0.6 to 1.7 GB, which fits on paper. Those tests used 2025 and 2026 flagships with text only; photos need more.
- iPhones limit how much memory one app may use. The app will need Apple's increased-memory setting, and still may be stopped on a 6 GB phone.
- 2020 graphics chips are much slower, so photos may take well over the 5-second target. That delays only the suggestion, never the medic.

Keep answers short: a fixed JSON form of about a dozen fields, not sentences. Shrink photos before analysis.

## 4. Running it

| Option | For | Against |
|---|---|---|
| **LiteRT-LM (recommended)** | Google's own runtime; source of the speeds above; 2.5 GB file; vision loads on demand | No Rust interface, so we wrap its C++ library. Its Swift interface is an early preview. |
| llama.cpp through `llm-core` (fallback) | Already in our Rust code; its model list includes `gemma4` | Google's 4-bit file plus vision part is 4.3 GB; speed and vision support untested here |

One Rust trait hides the choice: load, describe, cancel, unload.

## 5. Loading and unloading

| Model | Loads | Unloads |
|---|---|---|
| Whisper | When a casualty opens | 60 s after the last casualty closes, or under memory pressure |
| Gemma | When the camera opens, a photo is queued, or a roster needs it | 30 s after the work is done; at once on backgrounding, low memory, heat or low battery |

On phones with 8 GB or less, only one is resident at a time and Whisper wins. iOS restricts GPU work in the background, so photos are processed only while the app is open.

## 6. Speech in noise

whisper-tiny's published error rate is 7.5% on clean read speech and 17.2% on harder recordings. No figures were found for gunfire, rotor noise or medic speech, and Whisper is known to invent text during silence and noise. Hence:

1. Filter out non-speech before transcribing.
2. Bias the model toward the TCCC word list and the names on the loaded roster.
3. Accept only phrases the parser recognizes; the rest goes to Notes.
4. Keep everything amber until confirmed.
5. Test with recorded battlefield noise. Move to base if tiny misses the target.

## 7. Milestone 0 test

On an iPhone 12 Pro and a 2020 Android with 6 GB, run about 100 moulage or simulated images (no real patients) and 20 synthetic rosters. Record load time, seconds per image, peak memory, heat after 20 images, correct fields, wrong fields and "can't tell" rate, for both runtimes. **Wrong fields matter most.**

## Sources

- [Gemma 4 E2B for LiteRT-LM](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm), [4-bit GGUF](https://huggingface.co/google/gemma-4-E2B-it-qat-q4_0-gguf), [speeds](https://developers.google.com/edge/litert-lm/models/gemma-4), [LiteRT-LM](https://github.com/google-ai-edge/LiteRT-LM)
- [LFM licence](https://huggingface.co/LiquidAI/LFM3-VL-2B/raw/main/LICENSE), [structured photo test](https://huggingface.co/LiquidAI/LFM2.5-VL-450M-Extract) (run by Liquid AI)
- [whisper-tiny](https://huggingface.co/openai/whisper-tiny), [whisper.cpp files](https://huggingface.co/ggerganov/whisper.cpp), [Whisper invention study](https://arxiv.org/abs/2402.08021)

## Results so far (15 December 2026)

Gemma 4 E2B in the real app, on an Android 14 emulator with 6 GB of memory, processor only, two public-domain US military training photos:

| Photo | Time | Memory while loaded | Suggestions | Right? |
|---|---|---|---|---|
| Thigh bleeding, tourniquet going on | 28 s, includes loading | 2.35 GB | Laceration right thigh; laceration left thigh; tourniquet visible | Right thigh and tourniquet yes. Left thigh no. |
| Manikin, chest and head wounds | 17 s | 2.35 GB | Wound head; wound chest, side not clear; tourniquet visible | Plausible |

Memory fell back after the 30-second unload. Two photos on an emulator prove that it runs, not that it is accurate or that a real 2020 phone can hold it. The 100-image test above is still to be done. If the model closes the app twice in a row, TacCare turns it off and says so.

To load the model without downloading it in the app (debug builds): push the file to `/data/local/tmp/g.litertlm`, then run `tests/device/photo.mjs`.

## Dictation, measured (15 December 2026)

Synthetic voices on a desktop, scored by what lands on the card, not by the words. No medic, weapon or aircraft was recorded. Treat these as a way to compare settings, not as field accuracy.

| Set | First version | Now | Wrong entry | Asked to say it again |
|---|---|---|---|---|
| 25 phrases, clear speech | not split out | 25 of 25 | 0 | 0 |
| 25 phrases, 6 conditions (fast, noise, far, muffled) | 48 of 150 | 100 of 150 | 11 | 30 |
| 20 other phrases and voices, 6 conditions | not measured | 77 of 120 | 3 | 30 |

Mistakes in the second set were later read and some were fixed, so it is no longer fully independent.

- **Speech far from the phone is still poor** (6 of 25). Hold the phone close.
- Do not shorten whisper's 30-second window (`audio_ctx`) to save time. It turned words into gibberish and was the main fault in the first version.
- The decoder is nudged toward the phrases in `voice::SAID`. "Right eye" and "left eye" are left out on purpose, because the model writes "eye" for "thigh".
- Below a confidence of -0.5 (mean log probability) nothing is filled in and the medic is asked to say it again.
- Android records natively at 16 kHz from the speech recognition microphone. iPhone records in the web view.
- The phone build uses the dot-product and half-precision instructions. A phone without them is told that dictation is not available.
- Clips under 6 seconds are read once. Same score on both sets, 15 to 40% faster, and no more "Seven. Seven."
- About 4 s for a 5-second clip on the emulator, whose processor lacks the instructions that make this fast on a phone. Not yet measured on a real phone; SPD-8 asks for 1.5 s.

`crates/speech/examples/bench.rs` scores a folder of clips. `tests/device/mic.mjs` speaks them into a running phone's microphone.
