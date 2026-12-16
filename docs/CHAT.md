# Chat and Walk me through

Plan, 15 December 2026. Not built yet. Asked for by the product owner: a combat lifesaver who does not remember what to do opens a casualty and is talked through it, by voice or by touch, and the card fills itself in.

Source for all clinical content: TCCC Guidelines, 01 May 2026 (`clinical-guidelines-2026-en.pdf`, 17 pages, SHA-256 `340a17a0...a019b6`).

## 1. What the person sees

**Chat** is the fourth mode beside Card, Body and Talk. It always belongs to the casualty on screen; that name and color band stay at the top, and tapping the band changes casualty.

```
+--------------------------------+
| C3  DOE, J            [change] |   who this is about, always visible
+--------------------------------+
|  Walk me through               |   the one big button
|  Step by step, out loud        |
+--------------------------------+
|  "When did his tourniquet      |
|   go on?"                      |
|  14:32, left leg. 41 min ago.  |
|  From this card                |   every answer says where it came from
|                                |
|  "When can it come off?"       |
|  ...                           |
|  TCCC, Field Care 6b           |   tap to read the guideline itself
+--------------------------------+
| [type]            (mic) (hands-free)
+--------------------------------+
```

**Walk me through** fills the screen. One question at a time, very large, read aloud, with the answers as big buttons. Saying the answer does the same as tapping it.

```
  Massive bleeding            2 of 9
  Is there heavy bleeding
  you can see?
  [ Yes ]  [ No ]  [ Not sure ]
  ------------------------------
  On the card: GSW left thigh
  [Back]  [Repeat]  [I did this already]  [Stop]
```

An instruction looks different from a question: one action, the picture of where on the body, "Done" and "I can't". Timed steps (three minutes of pressure) count down on screen and aloud.

## 2. Rules that do not bend

1. **The steps are written down, not made up.** Walk me through follows a fixed script taken from the guidelines, each step carrying its section number. The AI never chooses the next step and never invents one. It is used only to understand a spoken answer that the plain matcher could not, and to explain a step when asked. A small model on a phone can be confidently wrong, and here that could kill someone.
2. **Chat answers only from two places:** this casualty's record and the guidelines. If neither holds the answer, it says "That is not in the TCCC guidelines or on this card." Off-topic questions get the same answer.
3. **Guideline words come first.** The matching passage is shown at once, before the AI's shorter wording, and stays one tap away.
4. **No number that is not in the source.** A dose, time, size or count in an AI answer must appear in the passages or the record it was given. If not, the AI's wording is dropped and the passage alone is shown.
5. **Nothing leaves the phone.** No network, no account. Conversations are stored with the casualty, encrypted, and are wiped with it. They are not sent to an EHR.
6. **It works without the 2.5 GB model.** Walk me through, questions about the record, and guideline search all run without it. The model only adds free-form wording.

## 3. Walk me through

- Opens with the phase: under fire, or safe enough to treat. Under fire it is three steps: get to cover, stop heavy limb bleeding, move.
- Then M-A-R-C-H-P-A-W-S in the guideline's order, then evacuation and reassessment.
- **It reads the card first** and skips what is already done: "A tourniquet is on the left leg, 14:32. Is the bleeding stopped?"
- It branches on answers: where is it bleeding, limb or groin/armpit or neck, did the tourniquet stop it, if not a second one beside it.
- "Not sure" is always allowed and leads to how to check.
- It comes back by itself to recheck tourniquets, breathing and alertness.
- At any point the person may ask a question. It answers from the guidelines and returns to the same step.
- **Every answer is written to the card as it is given**, with the time. A tapped answer is confirmed. A spoken one is read back ("Tourniquet, left leg, 14:32") and marked to confirm if the person does not agree to it.
- It can be stopped and picked up later at the same step, also by the next person after a hand-off.
- **By role.** Steps beyond the person's training are not walked through. They become "This needs a medic. Call for one now," and the walk goes on. The guidelines themselves say only that ASM/CLS should not convert tourniquets, and that some procedures are for trained medical personnel, so the full list by role must come from a clinician (see 7).

## 4. Voice

- **Speaks** with the phone's own voice, offline. On by default in Walk me through, with a mute that is always on screen. Light and noise discipline: it follows the phone's volume and uses an earpiece when one is connected.
- **Listens** in three ways, chosen on screen: hold the button; hands-free, where it listens after each question until a pause; and "Hey TacCare".
- **"Hey TacCare"** works only while the app is open on a casualty in Chat or Walk me through. A cheap loudness check runs all the time; only when someone speaks does whisper-tiny look for the phrase. Sound is never stored. A clear mark shows when it is listening.
- It does not listen to itself: the microphone is off while it speaks.
- To prove before relying on it: how often it misses the phrase, how often it wakes by mistake in noise, and the battery cost of an hour.

## 5. The guideline library

- The PDF becomes about 80 passages, cut at the guideline's own steps, each with its section, phase, page and parent headings. Checked by hand against the PDF, because a dose cut from its drug is dangerous.
- Each passage is turned into a vector when the app is built and ships inside it. At this size it is a flat file of well under 1 MB; a database server would add nothing.
- The question is turned into a vector on the phone by a small embedding model (about 25 MB; candidate: Snowflake arctic-embed-xs, made in the US, Apache 2.0). Search combines that with plain word matching, because "TXA" and "NPA" must match exactly.
- A question that matches nothing well enough is refused before the AI is asked.
- The library has a version. A new guideline means new passages, new vectors and a clinician's check of the walk script, all together.

## 6. Questions about the casualty

Times, doses, totals, trends and "what has been done" are worked out from the record by code, not by the AI: "How long has the tourniquet been on?", "How much ketamine has he had?", "What is still missing?" A choice of "All my casualties" answers status questions such as who is most urgent by evacuation category, but Walk me through always needs one casualty.

## 7. Decisions needed from people

1. **A clinician must approve the walk script and its wording** before it is used on anyone. Until then it carries "Training use only" on screen.
2. **What each role may do.** The guidelines do not list it. The CoTCCC skill sets by role are needed.
3. Supplement A (triage) is cited by the guidelines but is not in the PDF. Without it there is no triage advice.

## 8. Order of work

| Step | Result | Passes when |
|---|---|---|
| 1 | Walk script as data, engine, card writing | Every path ends; every step cites a section; nothing is skipped for an unanswered question |
| 2 | Walk screen, speaking, spoken answers | 25 spoken answers through the emulator's microphone; usable one-handed |
| 3 | Guideline library and search | The right passage is in the first three for 95% of 100 test questions; 50 off-topic questions all refused |
| 4 | Chat, with record answers and the AI's wording | No unsupported number in 200 answers |
| 5 | Hands-free and "Hey TacCare" | Wake test in recorded noise, battery measured |
