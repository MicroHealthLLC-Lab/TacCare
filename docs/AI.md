# Using the AI, and the advice, across TacCare

Asked for 15 December 2026: use Gemma 4 E2B for more than photos, and let the app suggest what to do next, how the casualty is doing, and the evacuation category, from what has been documented. **Training use only until a clinician approves the rules below.**

## 1. Analysis: where things stood

| Area | Source | State before | What it costs the person |
|---|---|---|---|
| Gemma 4 E2B | `src-tauri/src/lib.rs` `think()`, `Vision.kt`, `Gemma.swift` | Runs text or photo, 2,048 tokens, one request at a time. Used only for photo descriptions. | A 2.5 GB download for one feature |
| Dictation | `crates/core/src/voice.rs` | Fixed words. What it does not know goes to Notes, word for word. | "His wrist pulse is thready" is a note that nothing acts on |
| Chat | `chat_find`, `crates/guide` | Search puts up the passage, or asks which of three. No idea of this casualty. | Messy questions end in "which do you mean?" or "not in the guidelines" |
| AI wording of answers | `chat_words`, `WORDING = false` | Off. 190 answers read: no wrong number, some wrong meanings. | See [CHAT.md](CHAT.md) section 7 |
| What to do next | `timers::chips` | Clocks only: tourniquet, TXA, ketamine, calcium, neuro check | Findings do not lead to anything |
| Evacuation category | `Body::Evac`, set by hand | Never suggested. Supplement A was missing. | Easy to leave blank, or out of date after the casualty gets worse |
| Trend | `ask::record` | Last two values, if asked | Nobody is told that a pulse is climbing |
| Walk me through | `walk::hear` | Word lists. Unknown answer: "Say that again." | Extra turns |
| Photo findings | `photo.rs` | Text beside the photo, never on the card | Must be entered again by hand |
| ID and dog tag | `lens::Scan`, `ident.rs` | A live view with a finder the shape of a barcode. Text reading by the phone, fixed rules for the fields. Matches the roster only. | Worn tags and odd layouts fail; a person with a record already gets a second one |
| Finding a record | chips along the top, "Closed cards" in the menu | No search | Slow with many casualties |
| Roster | `roster::parse` | Unknown headings wait for "Fix columns" | Manual work |

Impact: new `advice.rs` and `ai.rs` in the core, new commands in the shell, a strip and a sheet in the UI, one new entry method (`Ai`). The record format gains that method, so both phones need this version to hand over a casualty with AI entries.

## 2. How the work is divided

A 2-billion-weight model reads messy language well and reasons about care badly. We measured the second part. So:

1. **Gemma understands.** It turns words and pictures into one of a fixed list of findings, passages, answers or columns. It picks; it does not write care advice.
2. **Rules advise.** What to do next and the evacuation category come from written rules, each with its guideline section. Same record, same advice, with or without the AI.
3. **The person decides.** Everything is a suggestion with its reason. Nothing changes the card or the category without a tap.

What Gemma finds feeds the rules. That is how the AI improves care advice without inventing it.

Fixed limits: every AI answer is checked by code and dropped if it fails; a finding must quote words that are really in the note; left or right is taken from those words, never from the model; numbers are never taken from the model; AI entries are marked and wait for a person; the AI never delays a tap, dictation or speech; nothing leaves the phone; everything still works without the download.

## 3. Plan

| ID | What | By | Passes when |
|---|---|---|---|
| A1 | **Next steps.** From the card: what TCCC says to do now, most urgent first, with why and the section. One tap records it as done. | Rules | Each rule has a test; every section opens its passage |
| A2 | **By role.** Beyond the person's level it says to get a medic, as the walk does. | Rules | Tested for four roles |
| A3 | **Evacuation category.** Suggests Urgent, Priority or Routine with reasons. Says what is missing instead of guessing Routine. Never suggests expectant. | Rules | Scenario table passes; one tap sets it; it speaks up again if the casualty gets worse |
| A4 | **Getting worse or better.** Compares vitals over time. | Rules | Tested on rising, falling and flat series |
| A5 | **Cautions.** Drug against a recorded allergy, TXA after 3 hours, ketamine without AVPU, blood without calcium, low oxygen | Rules | Tested |
| A6 | **On screen.** One line under the casualty's name on Card, Body and Talk; tap for the list. Not on the under-fire screen. "Not now" hides one. | UI | Browser tests, four layouts, light and dark |
| A7 | **Who goes first.** Order of all casualties, with the suggested category where none was set | Rules | Tested |
| G1 | **Read notes.** Leftover dictation and notes become findings and treatments to confirm, in quiet moments | Gemma | On a written test set of notes: no wrong side, no finding from a denied one ("no trouble breathing"), and most real findings found |
| G2 | **Understand the question.** When search is not sure, Gemma first says whether it is about a casualty at all, then picks passages from the list of titles. If it and the search name the same one, that is the answer. If not, the person is asked which was meant | Gemma | Better than search alone on the test questions, and off-topic still refused |
| G3 | **Answer with the right lines.** Gemma points at the lines that answer; the guideline's own words are shown | Gemma | No worse than the present choice of lines on the test questions, otherwise stays off |
| G4 | **"For this casualty."** Under an answer: what this card says about it, such as time since injury and whether TXA was given | Rules | Tested |
| G5 | **Ask about the patient.** "How is he doing?", "Is he getting worse?", "What am I missing?", "What category?" | Rules | Tested |
| G6 | **Understand an answer in the walk.** When the word lists fail: "Did you mean: Weak?" | Gemma | Never records without a yes |
| G7 | **Roster columns.** Suggests what unknown columns are. Values always come from the file. | Gemma | Tested on odd headings |
| G8 | **Photo findings to the card.** Confirming one puts it on the body, and the rules see it | Rules | Tested |
| I1 | **Photograph the ID.** The finder is the shape of a card or a dog tag, not a barcode, and the person takes a picture. Barcodes in the picture are still read first. | UI | Both shapes seen on the phone |
| I2 | **Read the ID with Gemma.** Name, rank, service, DoD ID, last 4, blood type, allergies, from the picture together with the phone's own text reading. Every value must also be in the text reading, or it is marked to check. | Gemma | On made-up test cards and tags: no wrong value shown as certain |
| I3 | **Add or match.** The scan is compared with every record and the roster on this phone. One match: open it. Several records for one person: all are listed. None: start a casualty or put the name on the one that is open. | Rules | Tested on same person, same name, misread digit |
| I4 | **Find a record.** Search every casualty on this phone, open or closed, by name, last 4, DoD ID, number, unit, injury or treatment. By typing or by voice. | Rules, UI | Two taps from any screen |
| S1 | **One AI setting**, with the download where it can be found and what it adds | UI | Seen on the phone |
| S2 | **Order of work.** A question goes before notes and photos. Notes wait until the person has stopped for a moment. | Shell | Tested on the emulator |
| S3 | **Supplement A** in the guideline library, so triage questions are answered and the category has its source | Library | Earlier question tests do not get worse |
| D1 | Requirements, models, clinical content and chat documents brought up to date | Docs | Read through |

Left out on purpose: the AI writing care instructions in its own words (measured, sometimes dangerous); reading vital signs off a monitor photo; filling a card from a photo of a paper card. The last two are worth a trial of their own, with real pictures.

## 4. Evacuation rules

Definitions are from Supplement A (Triage in TCCC), section 2. Examples are from the Ranger Medic Handbook 2025, page 28, which the 2021 Advanced Ranger First Responder Handbook matches.

| Category | Suggested when the card shows |
|---|---|
| Urgent | Signs of shock; airway trouble or an airway procedure; a tension pneumothorax treated; low oxygen; a wound to the chest, abdomen, pelvis, groin or neck; bleeding not controlled, or a junctional or truncal tourniquet; major amputation; burns over 20% or of the face; suspected moderate or severe TBI; blood given |
| Priority | A limb tourniquet on with bleeding controlled; suspected fracture; an eye injury; burns from 10% to 20%; blunt injury to the trunk |
| Routine | Alert, a pulse recorded, an injury recorded, and none of the above |
| No suggestion | Not enough recorded. It names what is missing. |

Time goals in that handbook: Urgent within 2 hours, Priority 4, Routine 24.

It does not call anyone expectant, and does not choose "Urgent Surgical": both are for a medic or commander.

## 5. What was measured

Gemma 4 E2B, the same file as on the phone, run on a desktop processor, 16 December 2026. "Unseen" sets were written after the method was settled. All of them were written by one author, so real medics will phrase things differently.

| Use | Test | Result | Decision |
|---|---|---|---|
| Notes to findings (G1) | Unseen: 33 notes with something in them, 15 without | 33 of 33 found by the AI and the fixed words together, nothing wrong, nothing offered for the 15 | On |
| Unclear questions (G2) | Unseen: 40 questions, 10 off-topic | Right passage put forward or offered: 26 of 40 with the AI, 19 without. 9 of 10 off-topic refused, as before. Put forward as the answer: 13 of 16 right, against 12 of 15 without | On, and what the AI finds alone is only ever offered as "which do you mean?" |
| | Slangy set, 45 questions, used while choosing the method | 25 of 45 with the AI, 10 without | |
| Picking the answer's lines (G3) | 204 question and passage pairs, read by hand where they differ | Better for "When do I do a cric?", worse for "I did the needle and he is not better", where it chose "Continue to re-assess!" | **Off.** It showed that headings could stand as the answer; that is fixed for everyone |
| Cards and tags (I2) | 14 made-up cards and dog tags, each read with and without the phone's text reading | 100 of 106 fields right, 37 with the fixed rules. 4 wrong, all marked to check, none shown as certain. In the app on an Android emulator, with the phone's own text reading: 53 of 53, after two slips of the text reader found there were repaired | On |
| Answers in the walk (G6) | 21 odd answers | 15 right, 2 asked again, 4 wrong guesses | On: every guess is put as "Did you mean?" and needs a yes |
| Roster columns (G7) | 24 odd headings, also used while choosing the method | 23 right, 1 wrong. Asked all at once it was 7; now it is one column at a time, and code offers only the fields the values could be | On: each is put as a question and needs a yes |
| Cost | Desktop processor | About 1 s for a short question, 5 s for picking a passage, 9 s for a card. On the emulator: 2 s, 16 s, 14 s, and 13 s more the first time to load | Never waited for; the plain answer is on screen first |

Not shown by any of this: worn or curved metal tags, real ID cards, noise, and speed on a real phone.

`crates/guide/examples/ai.rs` and `ids.rs` write the prompts and grade the answers, `tests/ai/run.py` asks the model, `tests/ai/ids.sh` draws the cards, and `tests/device/ai.mjs` runs it all in the app.

## 6. Gap analysis

What was built was held against the table in section 3 on 16 December 2026.

| Gap found | What was done |
|---|---|
| A7: who goes first could only be asked in Chat | **Find a record** has a "Who goes first" order, with suggested categories marked as such |
| G2: asking Gemma alone answered 36 of 116 off-topic questions | It first says whether the question is about a casualty, and it can only confirm or offer, never answer by itself |
| G3: not better in every case | Left off, as the plan says. A heading can no longer stand as the answer |
| G7: a column with an unfamiliar heading was set aside before the AI was asked | Those columns are asked about now |
| G7: the first wording got 7 of 24 headings | Rewritten, 23 of 24 |
| I2: the phone's text reader writes "0STROM" for OSTROM and "HOLLOWAY- PIKE", and two wrong names were not marked | Both slips are repaired before the rules read them, and names the AI has the wrong way round are put right and marked |
| I2: half of a double name, or a blood type without POS or NEG | Double names are completed from the text; blood type is asked for with its sign |
| S3: no test that every suggestion's source opens | Test added |
| A3: the walk asked how fast they must leave without saying what the card points to | It says so now, and picks nothing |
| The walk noted heavy bleeding and never noted that it had stopped, so the card kept asking for a tourniquet and pointed to Urgent | It records it, place by place: one wound that stopped does not hide another |
| Chat moved its buttons just after opening, so about 1 tap in 14 was lost | Fixed, 40 of 40 |
| G6, G7, G8: no test through the screens | Added to `tests/ui/ai.mjs` and `tests/device/ai.mjs` |

Still open: approval of the rules by a clinician, real phones, real cards and metal tags, and questions and notes written by medics.
