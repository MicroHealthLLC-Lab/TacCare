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
| G2 | **Understand the question.** When search is not sure, Gemma picks the passage from the list of titles, or none | Gemma | Better than search alone on the test questions, and off-topic still refused |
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
