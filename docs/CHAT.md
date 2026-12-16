# Chat and Walk me through

Built 15 December 2026. **No clinician has checked the steps: training use only.** Asked for by the product owner: a combat lifesaver who does not remember what to do opens a casualty and is talked through it, by voice or by touch, and the card fills itself in.

Source for all clinical content: TCCC Guidelines, 01 May 2026 (`clinical-guidelines-2026-en.pdf`, 17 pages, SHA-256 `340a17a0...a019b6`).

## 1. What the person sees

**Chat** is the fourth mode beside Card, Body and Talk. It always belongs to the casualty on screen; that name and color band stay at the top, and the numbers above it change casualty.

**Walk me through** shows one question at a time, very large, read aloud, with the answers as big buttons. Saying the answer does the same as tapping it. The strip M A R C H P A W S shows how far along they are. An instruction has "Done" and "I can't". Three minutes of pressure counts down on screen. Every step links to the guideline passage it came from.

**Chat** shows each answer with its source: "From this card", or the guideline's own words with a link to the whole passage. When two passages fit about equally well it does not guess: it asks "Which of these do you mean?" and the person taps one or says "two".

## 2. Rules that do not bend

1. **The steps are written down, not made up.** Walk me through follows a fixed script taken from the guidelines, each step carrying its section number. The AI never chooses the next step and never invents one. It is not used in the walk at all. A small model on a phone can be confidently wrong, and here that could kill someone.
2. **Chat answers only from two places:** this casualty's record and the guidelines. If neither holds the answer, it says "That is not in the TCCC guidelines or on this card." Off-topic questions get the same answer.
3. **Guideline words come first.** The matching passage is shown and read aloud, with its topic first. The AI does not reword it.
4. **No number that is not in the source.** This holds if the AI's wording is ever switched on. A dose, time, size or count in an AI answer must appear in the passages or the record it was given. A dose must also stand on one guideline line together with the drug and the route the answer gives it, because "ketamine 100 mg IV" holds a true number and is still wrong. Numbers in the question do not count. If any of this fails, the AI's wording is dropped and the passage alone is shown.
5. **Nothing leaves the phone.** No network, no account. Conversations are stored with the casualty, encrypted, and are wiped with it. They are not sent to an EHR.
6. **It works without the 2.5 GB model.** Walk me through, questions about the record, and guideline search all run without it.

## 3. Walk me through

- Opens with the phase: under fire, or safe enough to treat. Under fire it is three steps: get to cover, stop heavy limb bleeding, move.
- Then M-A-R-C-H-P-A-W-S in the guideline's order, then evacuation and reassessment.
- **It reads the card first** and skips what is already done: "A tourniquet is on the left leg, 14:32. Is the bleeding stopped?"
- It branches on answers: where is it bleeding, limb or groin/armpit or neck, did the tourniquet stop it, if not a second one beside it.
- "Not sure" is always allowed and leads to how to check.
- At the end, "Check again" goes back over tourniquets, breathing and alertness.
- At any point the person may ask a question. It answers from the guidelines and returns to the same step.
- **Every answer is written to the card as it is given**, with the time. A tapped answer is confirmed. A spoken one is read back ("Tourniquet, left leg, 14:32") and marked to confirm if the person does not agree to it.
- It can be stopped and picked up later at the same step, also by the next person after a hand-off.
- **By role.** Steps beyond the person's training are not walked through. They become "This needs a medic. Call for one now," and the walk goes on. The guidelines themselves say only that ASM/CLS should not convert tourniquets, and that some procedures are for trained medical personnel, so the list by role follows the Joint Trauma System's "TCCC Skill Sets by Responder Level" (25 January 2024). A combat lifesaver is walked through needle decompression, chest seals, wound packing, splints and the wound pill pack, but not the pelvic binder, junctional tourniquet, IV or IO, TXA or ketamine.

## 4. Voice

- **Speaks** with the phone's own voice, offline. On by default in Walk me through, with a mute that is always on screen. Light and noise discipline: it follows the phone's volume and uses an earpiece when one is connected.
- **Listens** in three ways, chosen on screen: hold the button; hands-free, where it listens after each question until a pause; and "Hey TacCare".
- **"Hey TacCare"** works only while the app is open on a casualty in Chat or Walk me through. A cheap loudness check runs all the time; only when someone speaks does whisper-tiny look for the phrase. Sound is never stored. A clear mark shows when it is listening.
- It does not listen to itself: the microphone is off while it speaks.
- To prove before relying on it: how often it misses the phrase, how often it wakes by mistake in noise, and the battery cost of an hour.

## 5. The guideline library

- 50 passages, cut at the guideline's own steps by `scripts/cut-guide.py`, which checks that no letter of the PDF text is lost. 167 vectors, made ahead of time and shipped in the app.
- The question is turned into a vector on the phone by Snowflake arctic-embed-xs (US, Apache 2.0, 23 MB), run by plain Rust in `crates/guide`. Search joins that with word matching, because "TXA" and "NPA" must match exactly.
- A question that matches nothing well enough is refused before the AI is asked. A drug the guidelines do not name is never given a dose.
- A dose is always shown with its condition and its alternatives, never as a line on its own.
- A new guideline means new passages, new vectors (`cargo run --release -p taccare-guide --example index`) and a clinician's check of the walk, all together.

## 6. Questions about the casualty

Times, doses, totals, trends and "what has been done" are worked out from the record by code, not by the AI: "How long has the tourniquet been on?", "How much ketamine has he had?", "What is still missing?" "List all casualties" or "Who is most urgent?" answers for everyone on the phone, by evacuation category, but Walk me through always needs one casualty.

## 7. Measured (15 December 2026)

| What | Result |
|---|---|
| Right passage in the first three, on the 160 questions used for tuning | 159 of 160 |
| The same, on 50 questions written afterwards | 49 of 50 |
| Put forward as the answer, and right, on those 50 | 27 of 30. The 3 misses were neighbouring topics. For the other 20 it asks which passage is meant. |
| Off-topic questions not answered, not used for tuning | 39 of 45. The other 6 showed guideline text that did not fit the question. |
| Search on the emulator | 0.6 to 1.3 s |
| 1,600 random walks, four roles | every one ends; every step opens its passage |
| One leg wound, start to finish | 36 steps |
| Hands-free through the emulator's microphone, one clear synthetic voice for each answer | 34 and 35 of 36 steps taken the first time in two runs. One step has no test clip. |
| From the end of the answer to the next step, on the emulator | 4.6 and 6.0 s in the middle in two runs, nearly all of it whisper |
| "Hey TacCare" | woke for one phrase, ignored one ordinary question. That is a first check, not a wake test. |
| AI wording (Gemma 4 E2B), 190 questions, 30 of them with wrong doses, routes or times | No number that was not in the source. **Switched off all the same**, see below. |

**Why the AI's wording is off.** Every answer was read. The numbers were right and some of the meaning was not: "How do I pack a wound?" got "Do not pack any material into the wound", which is the rule for an open skull; "How much ketamine IM?" got the dose for sedation, not for pain; "He is allergic, which antibiotic?" got ceftriaxone without a caution. No check of words or numbers catches that, and a combat lifesaver would have no reason to doubt it. The code is kept behind `WORDING` in `src-tauri/src/lib.rs`, for a better model and a clinician's test.

Tests: `crates/core/tests/walk.rs`, `crates/guide/tests/model.rs`, `tests/ui/chat.mjs`, `tests/device/walk.mjs`, `tests/device/words.mjs`.

## 8. Still open

1. **A clinician must approve the steps, their order and their wording** before this is used on anyone. The screen says so until then.
2. Not tried on a real phone: speed, the phone's own voice, hands-free in noise, how often "Hey TacCare" misses or wakes by mistake, battery over an hour. The iPhone side is compiled, not tried.
3. Triage advice was added later from Supplement A. Its rules are in [AI.md](AI.md) and need the same clinical approval.
