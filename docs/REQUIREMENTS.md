# TCCC mobile documentation app: product requirements

Status: draft 3, 2026-12-15. Nothing is built yet.

Changed in draft 3: minimum phone set (section 5.8); roster layout defined in [roster/ROSTER-FORMAT.md](roster/ROSTER-FORMAT.md); product stated as independent of any one EHR.

Changed in draft 2: Gemma 4 E2B chosen as the vision model; unit roster with upload and automatic parsing added (section 6.2); card matched to DD Form 1380, JUL 2025; CUI markings added.

Companion documents:

- [CLINICAL-CONTENT.md](CLINICAL-CONTENT.md): every field, pick list and timer, traced to the 01 May 2026 TCCC Guidelines and DD Form 1380 (JUL 2025).
- [MODELS.md](MODELS.md): the chosen vision and speech models, and how they run.

## 1. The product in one paragraph

A phone app that lets anyone treating a casualty record what they did in one or two taps, by voice, or with a photo, with no signal and with gloves on. It opens on a digital DD Form 1380, JUL 2025 (the TCCC card). With the unit roster loaded, identifying a casualty is one tap or one scan. The user can switch to a body-map mode or a voice mode, and can mix all three on the same casualty. Everything is stored encrypted on the phone, syncs to a FHIR server when there is a connection, clears itself after syncing, and can be destroyed in under a second.

**The one rule that settles arguments:** the medic's hands and eyes belong to the casualty. If a feature adds a tap, a wait or a question to the fast path, it goes somewhere else.

## 2. Who uses it

| User | Guideline tier | What they need |
|---|---|---|
| Any service member, combat lifesaver | ASM / CLS | Tourniquet, time, mechanism, photo. May never have opened the app before. |
| Combat medic, corpsman | CMC | The full card, several casualties at once, handoff |
| Combat paramedic, nurse, PA, physician | CPP | The full card plus sedation, blood, advanced airway; receiving casualties |
| Evacuation crew | CMC / CPP | Take over a record, add serial vitals, hand off again |

## 3. What speed means here

These are acceptance criteria, measured on the slowest supported phone (decision D2), in airplane mode.

| ID | Action | Budget |
|---|---|---|
| SPD-1 | Tap to visible and haptic response | 50 ms |
| SPD-2 | Tap to safely saved on disk | 100 ms |
| SPD-3 | Cold launch to first recordable tap | 1.5 s |
| SPD-4 | Record a limb tourniquet with time, app open | 1 tap under fire, 2 taps otherwise |
| SPD-5 | Switch mode or casualty | 100 ms |
| SPD-6 | Camera button to ready to shoot | 500 ms |
| SPD-7 | Shutter to ready for the next photo | 300 ms |
| SPD-8 | End of a 10-second dictation to filled fields | 1.5 s |
| SPD-9 | Barcode scan of an ID to filled demographics | 1 s |
| SPD-10 | Emergency wipe, from trigger to data unrecoverable | 1 s |
| SPD-12 | Roster: first letters typed to matching names shown, 1,000 people loaded | 100 ms |
| SPD-13 | Roster file of 200 people to review screen (spreadsheet or CSV) | 5 s |
| SPD-11 | AI photo description | Background only. Target 5 s; no screen ever waits for it. |

**How the budgets are met: no large AI model sits on the fast path.**

- Taps go straight to the local database.
- Voice uses a very small speech model plus a fixed-vocabulary parser, not a language model.
- ID cards are read by barcode first, then by the phone's built-in text recognition.
- The vision model only describes photos, in the background, after they are already saved.

The reason is measurable. The best published phone figure for a 450-million-parameter vision model is 0.95 s for a small image and 2.4 s for a 512×512 image on a Galaxy S25 Ultra. Gemma 4 E2B, the chosen model, is several times larger. A medic cannot wait for either.

## 4. Principles

1. **A tap means "now".** Every entry is timestamped automatically. Correcting the time is optional: `-1`, `-5`, `-10 min` chips, or a time picker.
2. **Undo, not "Are you sure?"** Entries save immediately and a 10-second Undo appears. The only guarded action is the wipe.
3. **Nothing is required.** Any card can be saved and handed off with blanks. Blanks show as "not recorded", never as "normal".
4. **Never type if it can be tapped, scanned or spoken.** The keyboard opens only for "Other" and notes.
5. **The medic is the author.** Anything from voice or photo is marked unconfirmed until a person accepts it.
6. **One record, many views.** Switching modes never converts, loses or duplicates data.
7. **The app records care; it does not direct it.** Timers and drug picks follow the guidelines, but nothing blocks an entry.
8. **The wrong casualty is the worst error.** The current casualty's number and color are always visible.

## 5. The screens

### 5.1 The frame around every mode

```text
+--------------------------------------+
| [C1*] [C2] [C3] [+]        o OFFLINE |  casualty strip, sync state
| C1  SMITH J   URGENT   TQ R LEG 0:47 |  casualty band: never scrolls away
+--------------------------------------+
|                                      |
|          current mode                |
|                                      |
+--------------------------------------+
| Saved: TQ R leg 14:32         [UNDO] |  appears for 10 s
| [ CARD | BODY | TALK ]  (CAM)  (MIC) |  thumb zone
+--------------------------------------+
```

| ID | Requirement |
|---|---|
| FRM-1 | `+` creates a casualty in one tap with an automatic number (C1, C2...) and color. Identity can come later or never. |
| FRM-2 | The casualty band shows number, name if known, evacuation priority and the longest-running tourniquet clock. |
| FRM-3 | Microphone and camera are available in every mode. Voice and photo are inputs, not places you have to go. |
| FRM-4 | CARD is the default mode. The user's preferred mode is saved to their profile and used at launch. |
| FRM-5 | Primary controls sit in the bottom 60% of a phone screen, reachable by either thumb. A left-handed option mirrors the layout. |

### 5.2 Card mode (default)

It keeps the order, wording and grouping of the DD Form 1380, JUL 2025, so training carries over. It is redrawn for touch rather than shown as a picture of the form, because the paper checkboxes would be far too small for a gloved finger.

```text
 FRONT                                  BACK
+-------------------------------+      +-------------------------------+
| EVAC [URGENT][PRIORITY][ROUT.]|      | C  TQ    [EXTR][JUNC][TRUNC]  |
| Name ____  Last4 ____  [SCAN] |      |    DRSG  [HEMO][PRESS][OTHER] |
| [M][F]  Svc __ Unit __ Allrgy |      | A  [INTACT][NPA][CRIC][ET][SGA]|
+-------------------------------+      | B  [O2][NEEDLE-D][TUBE][SEAL] |
| M  [ARTY][BLUNT][BURN][FALL]  |      +-------------------------------+
|    [GREN][GSW][IED][LANDMINE] |      | C  FLUID  [+]                 |
|    [MVC][RPG][OTHER]          |      |    BLOOD  [+]                 |
+-------------------------------+      +-------------------------------+
| I  +TQ RA+  front  back +TQ LA+      | MEDS                          |
|    |NOW  |   (body)     |NOW  |      |  PAIN [KETAMINE][ESKET.][CWMP]|
|    +TQ RL+              +TQ LL+      |  ABX  [CEFADROXIL][CEFTRIAX.] |
|    |NOW  |              |NOW  |      |  OTHER[TXA][CALCIUM][ONDANS.] |
+-------------------------------+      +-------------------------------+
| S  TIME  14:32 | 14:41 |  [+] |      | [CWMP][EYE R][EYE L][SPLINT]  |
|    HR BP RR SpO2 AVPU PAIN    |      | [HYPOTHERMIA]                 |
+-------------------------------+      | NOTES            FIRST RESP.  |
        swipe to flip                  +-------------------------------+
```

| ID | Requirement |
|---|---|
| CRD-1 | Each checkbox is a full button. One tap marks it, timestamps it and saves it. |
| CRD-2 | Tapping a tourniquet box records "applied now". Type defaults to the user's kit (for example CAT) and can be changed. |
| CRD-3 | Tapping the body places an X. A chip row then offers the casualty's marked mechanisms, so the link from mechanism to wound that the paper form asks for takes one tap. |
| CRD-4 | Burns: tap regions to fill them; the app totals TBSA by the Rule of Nines and rounds to the nearest 10%. |
| CRD-5 | A vitals column is entered on large keypads that advance automatically. AVPU is four buttons; pain is 0 to 10. |
| CRD-6 | A medication is tap drug, then tap dose-and-route. The common choices are one tap each. |
| CRD-7 | Swipe or tap flips front to back. On wide screens both sides show together. |
| CRD-8 | The card exports as a PDF in the JUL 2025 layout, including its CUI markings and controlled-by block, and has a "copy to paper" view: large, high-contrast text in form order. |

**Paper still matters.** The July 2025 DD 1380 instructions require a completed card to be visibly attached to the patient. The app must make copying to paper quick; it does not replace the card unless policy changes.

### 5.3 Body mode (point and tap)

The second mode starts from the question a medic actually has: *where is it, and what did I do?*

```text
+--------------------------------------+
|            ( body, front )    [FLIP] |
|                 O                    |
|               --|--                  |   1. tap where
|                / \                   |
+--------------------------------------+
|  RIGHT LEG                           |   2. tap what
| +-----------++-----------++---------+|
| | TOURNIQUET|| PACK/GAUZE|| PRESSURE||
| +-----------++-----------++---------+|
| +-----------++-----------++---------+|
| |    GSW    ||  AMPUTATE ||  SPLINT ||
| +-----------++-----------++---------+|
+--------------------------------------+
| (M)  (A)  (R)  (C)  (H)  (P)(A)(W)(S)|   progress rail
+--------------------------------------+
```

| ID | Requirement |
|---|---|
| BDY-1 | Tapping a region shows at most six large actions that make sense there. Chest offers seal and needle decompression; a limb offers tourniquet; an eye offers shield and visual acuity. |
| BDY-2 | Tapping a MARCH-PAWS letter shows the actions for that step. This is the route for things with no location, such as drugs, blood and warming. |
| BDY-3 | The rail shows progress: filled = something recorded, hollow = nothing recorded, ticked = "checked, nothing needed" (long press). |
| BDY-4 | Every common intervention takes two taps: where, then what. |
| BDY-5 | Treated regions change color and carry an icon, so the body doubles as the summary. |

### 5.4 Talk mode (dictation)

Hold the microphone, talk, let go. The card fills in.

> "Gunshot wound right thigh, tourniquet right leg fourteen thirty-two, ketamine fifty IN, pulse one-twenty, he's responding to voice"

```text
+--------------------------------------+
| HEARD                                |
| "gunshot wound right thigh..."       |
+--------------------------------------+
| ? GSW           R thigh              |
| ? TOURNIQUET    R LEG     14:32      |  amber = not confirmed
| ? KETAMINE      50 mg IN  14:33      |
| ? HR 120     ? AVPU: V               |
+--------------------------------------+
| [      CONFIRM ALL      ]  [ REDO ]  |
+--------------------------------------+
```

| ID | Requirement |
|---|---|
| TLK-1 | Hold to talk by default. Tap to lock gives hands-free. The app is never always-listening unless the user starts it. |
| TLK-2 | Fields fill at once and stay amber until confirmed. One tap confirms all; tapping an item edits or removes it. |
| TLK-3 | Side of body, drug, dose and tourniquet time are shown largest, because those are the dangerous errors. |
| TLK-4 | Words that match nothing go to Notes as raw text. They are never dropped and never forced into a field. |
| TLK-5 | A voice-activity filter discards silence and noise before transcription. Speech models can invent words from noise; see MODELS.md. |
| TLK-6 | If the medic never confirms, the record still syncs, marked "dictated, unconfirmed". |
| TLK-7 | Audio is deleted after transcription by default. A policy setting may retain it. |
| TLK-8 | Optional spoken read-back through an earpiece: "Tourniquet, right leg, fourteen thirty-two." Off by default. |

### 5.5 Under-fire screen

In Care Under Fire the guidelines call for returning fire, cover and, if feasible, a hasty tourniquet. Detailed documentation is not part of that phase. This screen respects that: one hand, no reading, no navigation.

```text
+------------------+-------------------+
|                  |                   |
|    TQ  R ARM     |     TQ  L ARM     |
|                  |                   |
+------------------+-------------------+
|                  |                   |
|    TQ  R LEG     |     TQ  L LEG     |
|                  |                   |
+------------------+-------------------+
| [ NEXT CASUALTY ]   (CAM)     (MIC)  |
+--------------------------------------+
```

| ID | Requirement |
|---|---|
| CUF-1 | Four quadrants fill the screen. One tap records a tourniquet on that limb, now, with a distinct vibration. |
| CUF-2 | Reached from the lock screen of the app without signing in (SEC-4), and by an OS shortcut where the phone allows one (iPhone Action button or widget, Android tile). |
| CUF-3 | Quadrants show the casualty's right and left, labeled in words, matching the card. A setting flips them for a medic working from the casualty's head. |
| CUF-4 | No sound, no bright flash, dark by default. |
| CUF-5 | Leaving this screen opens the normal card with those entries already on it. |

### 5.6 Physical conditions

| ID | Requirement |
|---|---|
| ENV-1 | Touch targets: at least 60 pt with 8 pt gaps on primary actions, 48 pt elsewhere. Palm and wet-screen misfires are tested with nitrile and tactical gloves. |
| ENV-2 | Three themes: day (high contrast), night (dim), and blackout (minimum luminance, red on black). Night-vision compatibility must be tested, not assumed. |
| ENV-3 | No meaning is carried by color alone. Text contrast is at least 7:1 in the day theme. |
| ENV-4 | Quiet by default: haptics only. |
| ENV-5 | Screen stays awake while a casualty is open, with a policy-set relock time. |
| ENV-6 | Battery saver: below 20%, photo AI pauses. Documentation is never reduced. |

### 5.7 Phones, tablets and foldables

Layout responds to the window, not the device model, so split-screen and folding work the same way.

| Window width | Layout |
|---|---|
| Under 600 | One pane. Card front and back flip. |
| 600 to 840 (unfolded, small tablet) | Two panes: card front and back, or body plus actions |
| Over 840 (tablet) | Three panes: casualty list, card, timeline and photos |

| ID | Requirement |
|---|---|
| LAY-1 | Folding, unfolding or rotating keeps the casualty, scroll position and any half-entered value. |
| LAY-2 | No control or text crosses a hinge. Half-folded, the body sits on the top half and the actions on the bottom. |
| LAY-3 | Every screen works from 320 pt wide to a 13-inch tablet, and at 200% text size. |

### 5.8 Supported phones

Minimum: **6 GB of memory and released in 2020 or later**, iPhone or Android.

| iPhone | Memory | Supported |
|---|---|---|
| 12 Pro, 12 Pro Max, 13 Pro, 13 Pro Max | 6 GB | Yes |
| 14, 15 and later | 6 GB or more | Yes |
| 12, 12 mini, 13, 13 mini, SE (2022) | 4 GB | **No** |

Apple does not publish memory sizes; these come from [MacRumors](https://www.macrumors.com/2022/09/08/iphone-14-ram-amounts) and [9to5Mac](https://9to5mac.com/2023/11/18/iphone-ram-list/). On Android, the same model may be sold with different memory, so the app checks the device and not the name.

| ID | Requirement |
|---|---|
| DEV-1 | All speed budgets are tested on a 2020 phone with 6 GB: iPhone 12 Pro, and a 2020 Android with 6 GB (to be picked). |
| DEV-2 | The app checks memory at install and explains plainly if a phone is below the minimum. |
| DEV-3 | If Gemma cannot run reliably on a 6 GB phone, photo descriptions switch off on that phone and everything else stays. Documentation is never traded for AI. |
| DEV-4 | Security patches matter as well as age. Some 2020 Android phones no longer get updates (the Galaxy S20 family is one), and a security authorization may refuse them. |

## 6. Demographics

All of it is skippable. Nobody has to be identified before care is recorded.

### 6.1 Identifying a casualty

Fastest source first.

| Order | Source | Method |
|---|---|---|
| 1 | Unit roster | Tap the name, or type two or three letters |
| 2 | Barcode on an ID card | Built-in scanner, offline, near-instant |
| 3 | Printed text on an ID card | Phone's own text recognition plus field rules |
| 4 | Dog tags | Text recognition tuned for embossed metal, then vision model as fallback |
| 5 | Voice | "Smith, John, O positive, no known allergies" |
| 6 | Taps and keypad | Sex, service and blood type are buttons; only the name needs a keyboard |

| ID | Requirement |
|---|---|
| DEM-1 | One SCAN button detects card or tag by itself. The user never chooses which. |
| DEM-2 | Scanned values appear next to the cropped image for a one-tap accept. Blood type and allergies always need that accept. |
| DEM-3 | A scan immediately searches the local roster and, if online, the FHIR server. One exact ID match offers "Use this record". Several matches show a short list. A name alone never auto-selects. |
| DEM-4 | No match creates a provisional patient. Linking later keeps the original entries and their times. |
| DEM-5 | The battle roster number is generated from initials plus last four, as the form instructs. |
| DEM-6 | DoD ID number is the preferred identifier. A full Social Security number found on an older tag is reduced to the last four and never stored. |
| DEM-7 | ID images are deleted after acceptance by default. |
| DEM-8 | Choosing a roster entry fills name, last four, sex, service, unit, allergies and battle roster number in one tap. |
| DEM-9 | Saying a name in Talk mode suggests the closest roster entries. The medic taps one; a name alone is never matched automatically. |

### 6.2 Unit roster

The roster is loaded before the mission, so that in the field identity is a tap instead of typing.

```text
 1. ADD ROSTER           2. CHECK IT                        3. DONE
+------------------+   +--------------------------------+  +----------------+
| [ FILE         ] |   | 3rd PLT.xlsx      42 people    |  | 42 loaded      |
| [ PHOTO OF LIST] |   | 38 ready   3 check   1 skipped |  | Expires 30 JAN |
| [ PASTE        ] |   | ! JONES M   blood type "0+"?   |  |                |
| [ FROM SERVER  ] |   | ! LEE, K    no ID number       |  | [SHARE TO TEAM]|
| [ FROM A PHONE ] |   | ! SMITH J   already on roster  |  |                |
+------------------+   | [ LOAD 41 ]      [FIX COLUMNS] |  +----------------+
                       +--------------------------------+
```

**Getting it in**

| ID | Requirement |
|---|---|
| RST-21 | The app publishes one standard layout, with an Excel template it can share from the import screen: [roster/ROSTER-FORMAT.md](roster/ROSTER-FORMAT.md). Files that follow it load with no questions. |
| RST-22 | Files that vary from it are still parsed as fully as possible, using the rules in that document. |
| RST-1 | Import from Excel, CSV, Word, PDF, pasted text, or a photo of a printed list. Files open from the app or through the phone's share menu. |
| RST-2 | Also from the FHIR server, or from a teammate's phone by encrypted nearby transfer. One person prepares it and the whole team receives it. |
| RST-3 | All parsing happens on the phone, offline. A roster is never sent to an outside service. |

**Parsing it automatically**

| ID | Requirement |
|---|---|
| RST-4 | Find the header row and match columns by name, with known synonyms ("LNAME", "Last Name", "Soldier", "EDIPI", "DoD ID", "BT", "Blood"). |
| RST-5 | If headers are missing or unclear, recognize columns by content: 10 digits as DoD ID, A/B/AB/O with + or - as blood type, known ranks, service codes, M or F. |
| RST-6 | Split and clean names ("SMITH, JOHN A", "SSG Smith John"), and normalize rank, service and blood type. |
| RST-7 | Photos and scanned PDFs use the phone's text recognition first. Gemma is used only when a layout defeats the rules, and only to say which column is which. Values always come from the source, never from the model. |
| RST-8 | The mapping is remembered, so the same unit's next file loads without questions. |

**Checking it**

| ID | Requirement |
|---|---|
| RST-9 | One review screen shows how many are ready, need a check, or were skipped, with the problem rows first. Good rows load even if others have problems. |
| RST-10 | Nothing is guessed. An unreadable blood type, allergy or ID is left blank and flagged. From a photo, every blood type and allergy is shown beside its image for checking. |
| RST-11 | A blank allergy loads as "not recorded", never as "no known allergies". |
| RST-12 | Re-importing shows added, changed and removed people. DoD ID is the matching key. Without one, possible duplicates are flagged and not merged. |
| RST-13 | A change to the roster never alters a casualty record already started. |

**What it holds**

| Kept | Not kept |
|---|---|
| Name, rank, service, unit, sex, DoD ID, last four, blood type, allergies | Full Social Security numbers: cut to the last four during import, and never written to disk |
| Optional: weight, low-titer O donor status and test date, for a walking blood bank | Any other column: listed in the review and discarded |

| ID | Requirement |
|---|---|
| RST-14 | Roster blood type is labeled "from roster" with its import date. It is not proof of type for transfusion. |
| RST-15 | Several rosters can be loaded (own unit, attachments, partner force) and searched together. |

**Protecting it**

| ID | Requirement |
|---|---|
| RST-16 | Encrypted under its own key, and destroyed by the emergency wipe. A roster in enemy hands exposes a whole unit, so this matters as much as the casualty data. |
| RST-17 | Not readable in locked capture. Unlock first, or document now and attach the identity later. |
| RST-18 | Expires on a set date (default 30 days, adjustable) with a reminder beforehand. Expiry removes the roster, never casualty records. |
| RST-19 | Import, sharing and deletion are limited to permitted users and logged. The source file is not retained by the app. |
| RST-20 | The roster is not counted toward offload and is never offloaded. |

### 6.3 ID cards and dog tags

Dog-tag layouts differ by service and era. Parsing rules need real samples of each (decision D8). What the barcodes on current ID cards hold, and whether this app may decode them, must be confirmed with DMDC.

## 7. Photos and the vision model

| ID | Requirement |
|---|---|
| PIC-1 | The photo is saved, encrypted and timestamped before any AI runs. If AI fails, nothing is lost. |
| PIC-2 | Photos never enter the phone's gallery. Location metadata is stripped. |
| PIC-3 | The model answers a fixed question list, not free text: visible wound type, body region, side, tourniquet visible and on which limb, time written on it, dressing, chest seal, airway device, burn regions. |
| PIC-4 | Answers become amber suggestions attached to the photo. They are added to the card only when a person accepts them. |
| PIC-5 | The model must be able to answer "can't tell". It is never asked for severity, diagnosis or treatment. |
| PIC-6 | The model loads when the camera opens or a photo is queued. It unloads 30 seconds after the queue empties, and immediately on backgrounding, low memory, low battery or overheating. |
| PIC-7 | Speech and vision models are not resident together on phones with 8 GB of memory or less. Speech wins. |
| PIC-8 | Models arrive with managed deployment or over Wi-Fi before the mission, checksum-verified. The app is fully usable without them. |
| PIC-9 | Photo AI can be turned off by the user or by policy. |
| PIC-10 | The model is Gemma 4 E2B, targeted at every supported phone. Any that prove unable to run it keep every other feature, including photos, without AI descriptions. The app checks at setup and says so. |
| PIC-11 | When idle, Gemma re-reads dictation that fell into Notes and offers findings and treatments. They are held beside the card until a person takes them. It never holds up Talk mode. |

### The AI and the advice beyond photos

Full plan, rules and test results: [AI.md](AI.md).

| ID | Requirement |
|---|---|
| ADV-1 | From the card, the app says what TCCC calls for next, most urgent first, with the reason and the guideline section. One tap records it. Written rules decide this, not the AI. |
| ADV-2 | It suggests Urgent, Priority or Routine with reasons, says what is missing when it cannot, and speaks up again if the casualty gets worse. It never suggests expectant. |
| ADV-3 | Nothing changes the card or the category without a tap. Anything above the person's role says to get a medic. |
| ADV-4 | Advice is the same with and without the AI download. What the AI finds in notes and photos counts once a person has confirmed it. |
| IDP-1 | An ID card or dog tag is photographed in a frame of its own shape. A barcode in the picture is read first, then its text, then Gemma reads the picture. |
| IDP-2 | A value that only one reader saw, or on which they differ, is marked to check. A full social security number is never kept. |
| IDP-3 | The scan is compared with every record and the roster on the phone: open the one that matches, list them all if there are several, or add the person. |
| FND-1 | Any record on the phone, open or closed, can be found by name, number, unit, injury or treatment, typed or spoken, within two taps. |

## 8. Timers

Passive chips on the casualty band, with no pop-ups and no sounds. Sources are in CLINICAL-CONTENT.md.

| ID | Timer | Behavior |
|---|---|---|
| TMR-1 | Tourniquet | Counts up. Changes at 2 hours (conversion goal) and 6 hours (do not remove without monitoring and lab capability). |
| TMR-2 | TXA window | Counts down from 3 hours after injury, only if TXA is not recorded |
| TMR-3 | Ketamine or esketamine | Shows time since last dose; repeat interval is 30 minutes as needed |
| TMR-4 | AVPU before ketamine | Recording ketamine with no AVPU shows the four AVPU buttons beside Undo. Skippable. |
| TMR-5 | Calcium | Shows "calcium?" after the first blood product until recorded |
| TMR-6 | Neuro recheck | Every 5 to 10 minutes when moderate or severe TBI is marked |

Tourniquet events are separate entries: applied, reassessed, reapplied, converted, removed. The guidelines ask for the time of each.

## 9. Identity, sign-in and roles

| ID | Requirement |
|---|---|
| USR-1 | First-run setup, done once in garrison: name, service, rank, unit, role, identifier, kit defaults (tourniquet type, drugs carried), preferred mode. Target under 2 minutes, with organization sign-in filling what it can. |
| USR-2 | Roles: service member, combat lifesaver, medic, corpsman, flight medic, paramedic, nurse, nurse practitioner, physician assistant, physician, other. |
| USR-3 | Role changes which quick picks appear first. It never prevents recording care that was given. |
| USR-4 | First-responder name and last four fill in automatically on each card. |
| USR-5 | Unlock with Face ID, Touch ID or Android biometrics, with a 6-digit PIN always available. Masks, blood and gloves defeat biometrics, so the PIN is a first-class route. |
| USR-6 | Sign-in works offline for a policy-set number of days after the last online sign-in. |
| USR-7 | Every entry stores who, when, how (tap, voice, photo, scan) and on which device. |

## 10. Security and emergency wipe

| ID | Requirement |
|---|---|
| SEC-1 | All casualty data, photos and transcripts are encrypted on disk with a key protected by the phone's secure hardware. Each casualty has its own key. |
| SEC-2 | Excluded from cloud backup. Blurred in the app switcher. Screenshots blocked where the OS allows. Nothing clinical in notifications or logs. |
| SEC-3 | FIPS-mode cryptography where the platform build supports it. |
| SEC-4 | **Locked capture.** A locked app can start a *new* casualty and record to it, and can read nothing that came before. Entries are encrypted to a public key, so the locked phone cannot decrypt them once saved. The author is "not verified" until the owner unlocks and claims them. |
| SEC-5 | Too many wrong PINs locks reading. Locked capture keeps working, so a lockout never stops documentation. |
| SEC-6 | Filled cards are CUI. The JUL 2025 form is marked "CUI (when filled in)", category PRVCY, dissemination control FEDCON. Record and roster screens show a thin CUI banner, and every export carries the form's markings. |

### Emergency wipe

| ID | Requirement |
|---|---|
| WIP-1 | Triggers: (a) hold the wipe control for 2 seconds, then swipe, available even when locked; (b) a duress PIN that opens an empty, normal-looking app while wiping; (c) remote command at next contact; (d) optional: no unlock for a policy-set period. |
| WIP-2 | The wipe destroys the encryption keys first, which makes everything unreadable at once, then deletes files. It does not depend on overwriting flash storage, which is unreliable. |
| WIP-3 | It needs no network, shows no progress and makes no attempt to sync first. Transmitting could reveal a position. |
| WIP-4 | It also destroys sign-in tokens, the roster, the device credential and user identity. The app then looks newly installed. |
| WIP-5 | **Unsynced records are lost for good.** Setup and Settings say so plainly. The wipe itself does not stop to warn. |
| WIP-6 | An interrupted wipe finishes at next launch, before anything else runs. |
| WIP-7 | "Capture risk" toggle: turns off biometrics until the next PIN, because a face or finger can be used by force. |
| WIP-8 | A practice mode on synthetic data lets people rehearse it. |

A wipe cannot recall data already synced or handed to another device. The server side handles that by revoking the device.

## 11. Sync

Designed for links that appear for seconds and vanish.

| ID | Requirement |
|---|---|
| SYN-1 | The phone is complete on its own. No screen waits for a network. |
| SYN-2 | Every entry is an append-only event with a unique ID made on the phone. Corrections add a new event and mark the old one as entered in error. |
| SYN-3 | Upload order: identity and evacuation priority, interventions, drugs, vitals, notes, thumbnails, full photos. A 5-second window should move the facts that matter. |
| SYN-4 | Small batches, safe to resend. The server ignores duplicates by ID. Photos resume from where they stopped. |
| SYN-5 | Nothing is merged or overwritten automatically. If two people recorded different values, both are kept and shown. |
| SYN-6 | Both clocks are kept: phone time and server-received time. |
| SYN-7 | Download: casualties assigned or handed to me, updates to my open casualties, the authorized roster, guideline and pick-list updates. |
| SYN-8 | Settings: server address, sign-in, test connection, sync now, Wi-Fi only, data types up and down, pending count, oldest unsynced item, last error in plain words. |
| SYN-9 | **Radio silence.** One switch stops all app network and Bluetooth traffic. Nothing sends until it is turned off. |
| SYN-10 | Sync runs whenever the app is open. Background sync is best effort, since iOS decides when it runs; the app must not promise otherwise. |

### FHIR

| ID | Requirement |
|---|---|
| FHR-1 | FHIR R4, US Core where it applies, SMART on FHIR sign-in. Any conforming server can be configured. |
| FHR-2 | Uploads are transaction bundles with conditional creates. If a server lacks these, the app falls back to individual requests. |
| FHR-3 | This is a standalone product that works with any FHIR R4 EHR. Standard FHIR is the main path; each EHR's differences live in a small adapter, and SimplR EHR is the first one. Nothing in the app depends on SimplR. |
| FHR-5 | On connecting, the app reads the server's capability statement and adjusts to what it supports. Anything it cannot accept is listed in plain words and kept on the phone. |
| FHR-6 | More than one server can be configured, one active per deployment. Tested against SimplR EHR and at least one unrelated FHIR server before release. |
| FHR-4 | Entries from voice or photo carry Provenance stating the method and whether a person confirmed it. |

| Recorded item | FHIR resource |
|---|---|
| Casualty, medic | Patient; Practitioner and PractitionerRole |
| Episode of field care | Encounter (class: field) |
| Wound, burn, mechanism | Condition and Observation with body site |
| Tourniquet, airway, needle decompression, dressing, splint, warming | Procedure with body site, time and device |
| Vitals, AVPU, pain | Observation (LOINC, UCUM) |
| Drug, fluid, blood | MedicationAdministration (blood representation to agree with the receiving system) |
| Allergy | AllergyIntolerance |
| Photo | Media or DocumentReference with Binary |
| The card itself | Composition, plus a PDF as DocumentReference |
| Who, how, confirmed | Provenance |

### Handoff without a network

| ID | Requirement |
|---|---|
| HND-1 | Show a QR code holding the essential record (identity, mechanism, injuries, treatments with times, last vitals). The receiver scans it and continues the same casualty. |
| HND-2 | Send one casualty or all open ones, with photos, to one or more nearby phones over Bluetooth, encrypted with a one-time QR key or 6-digit code. Both timelines record who handed over to whom. Off while radio silence is on. |
| HND-3 | A MIST summary can be read aloud in under 30 seconds. |

## 12. Storage and offload

| ID | Requirement |
|---|---|
| STO-1 | Default limit 2 GB of casualty data, adjustable in Settings. AI models are counted and shown separately, so installing one does not trigger offload. |
| STO-2 | Offload starts at the limit and stops at 80% of it. |
| STO-3 | A record qualifies only if it is closed, every part is acknowledged by the server, and the checksum matches. |
| STO-4 | Order: oldest closed casualties first; full photos, then thumbnails, then the record. |
| STO-5 | A stub remains (casualty number, date, "on server") and can be downloaded again. Policy can remove stubs too. |
| STO-6 | **Unsynced data is never offloaded.** If unsynced data alone exceeds the limit, the app keeps recording, stores new photos at lower resolution and shows a warning. |
| STO-7 | Optional age rule: remove synced records after N days regardless of size. "Remove synced now" is always available. |
| STO-8 | Offloading destroys that casualty's key as well as its files. |

## 13. Architecture

```text
+-------------------------------------------------------------+
| UI: Card | Body | Talk | Under fire | Settings              |
+-------------------------------------------------------------+
| Rust core (no UI, no platform code)                         |
|  event log | card projection | clinical content | timers    |
|  voice parser | ID parsers | FHIR mapping | sync | offload  |
+---------------------+-------------------+-------------------+
| Encrypted SQLite    | Model runner      | mh-core, applock  |
| and photo store     | whisper.cpp,      | keys, biometrics, |
|                     | LiteRT-LM (Gemma) | wipe, network     |
+---------------------+-------------------+-------------------+
| Thin Swift and Kotlin: camera, scanner, OCR, shortcuts      |
+-------------------------------------------------------------+
```

**Recommendation: Tauri 2 with a Rust core and a Rust (Leptos) interface.** MicroHealth already ships Tauri on both platforms. `mh-tauri-crates` already provides:

| Need | Already exists |
|---|---|
| PIN, biometrics, secure hardware keys, relock | `tauri-plugin-mh-applock` |
| Key-destroying local wipe | `wipe_local()` in the same plugin |
| Memory check and low-memory signal; fallback model runner | `llm-core` and the applock plugin |
| Encryption, resumable checksum-verified download, device sign-in | `mh-core` |

Some Swift and Kotlin is unavoidable for camera, scanning and biometrics. Everything else is Rust.

**The risk** is launch time, because the interface runs in the system web view. Milestone 0 measures SPD-1 and SPD-3 on the slowest phone. If it misses, the same Rust core gets native SwiftUI and Compose screens. That choice is made before screens are built.

Existing behavior to change: the applock plugin demands an online sign-in after five wrong PINs. SEC-5 needs locked capture to survive that.

## 14. Decisions

### Made

| # | Decision |
|---|---|
| D1 | Vision model is Gemma 4 E2B, because its Apache 2.0 licence has no revenue limit |
| D3 | Phones hold a unit roster, with upload and automatic parsing |
| D10 | The card follows DD Form 1380, JUL 2025 |
| D2 | Minimum phone: 6 GB of memory, released 2020 or later |
| D12 | We define the roster layout, and parse variations as well as possible |
| D13 | Standalone product. Integrates with SimplR EHR and with other EHRs. |

**The roster belongs to this app.** It is loaded and stored here, so it needs no change to SimplR EHR. SimplR's own rule against keeping patient lists on devices only means SimplR will not supply the roster; units upload it.

### Still needed

| # | Decision | Recommendation | Blocks |
|---|---|---|---|
| D14 | Which 2020 Android is the test floor | Pick the 6 GB model most common in the target units that still gets security patches | Android speed criteria |
| D4 | SimplR EHR registers only managed *tablets* as devices | Add managed phone classes | SimplR sync |
| D5 | Which FHIR server the military customer will use | Ask early. The theater systems found in research are BATDOK-J, OpMed CDP, MHS GENESIS-Theater and OMDS; no public FHIR interface for them was found. | Real-world sync |
| D6 | DoD authorization to operate | Start the security authorization early | Fielding |
| D11 | Who may load and share a roster, and how long it lasts | Medic or unit leader; 30 days | Section 6.2 |
| D7 | Whether the digital card may stand in for paper | Assume no | CRD-8 |
| D8 | Sample ID cards and dog tags for each service | Use specimens or mock-ups, not real people's IDs | DEM-1 to DEM-3 |
| D9 | Evacuation categories: the card has 3, SimplR has 5 | Show 3; let advanced roles pick all 5 | Export mapping |

## 15. Milestones

| M | Delivers | Passes when |
|---|---|---|
| 0 | Speed proof: shell app, one tap saved, whisper-tiny on both floor phones; Gemma 4 E2B on the same two 6 GB phones | SPD-1, 2, 3 and 8 pass; UI framework chosen; Gemma shown to run, or not, on 6 GB |
| 1 | Card mode, under-fire screen, casualty strip, encrypted store, PIN and biometrics, wipe, roster import from Excel, CSV and paste | A medic in gloves completes a scripted casualty offline; wiped data is shown to be unrecoverable |
| 2 | Body mode, timers, PDF, QR handoff | Every common intervention takes two taps or fewer |
| 3 | Talk mode, ID and dog-tag scan, roster from photo and PDF | Error targets in section 16 are met with recorded battlefield noise |
| 4 | FHIR sync both ways, roster from server and between phones, offload, radio silence | Survives a link cut at every step with no loss and no duplicates |
| 5 | Photo AI | Meets the wrong-suggestion limit; otherwise it ships switched off |
| 6 | Tablet and foldable layouts finished, field trial, security authorization evidence | User acceptance by medics |
| 7 | Chat and Walk me through, see [CHAT.md](CHAT.md) | The checks in CHAT.md, section 8 |

Tablet and foldable layouts are built responsively from Milestone 1; Milestone 6 is the finishing pass.

## 16. How we will know it works

| Test | Target |
|---|---|
| Scripted casualty (GSW thigh, tourniquet, ketamine, TXA, two sets of vitals), trained medic, gloves, night theme | Faster than paper, with fewer omissions |
| Untrained user records a tourniquet from a locked phone | Under 5 seconds, no instruction |
| Voice: wrong side, drug, dose or tourniquet time that gets past the confirm screen | Zero in the test set |
| Voice: correct fields in recorded vehicle, rotor and gunfire noise | 90% or better. If whisper-tiny cannot reach it, move to base. |
| Photo AI: suggestions that are wrong | Under 5%, with "can't tell" counted separately |
| App killed or battery pulled at random during entry | No saved tap lost |
| Roster: files in our layout load with no questions | All |
| Roster: files that vary load with no column fixes | 90% |
| Roster: wrong blood type, allergy or ID loaded without a flag | Zero in the test set |
| Wrong-casualty entries with three open casualties | Zero in the trial |

The error targets are proposals for clinical review, not published standards.

## 17. Out of scope for version 1

Setting the evacuation category without a person, AI-written care instructions, always-on listening outside hands-free chat, live video analysis, vital-sign monitor connections, the 9-line MEDEVAC form, the canine card, and prolonged casualty care flowsheets. The 9-line and monitor connections are the strongest candidates for version 2.

## 18. Sources

- TCCC Guidelines, 01 May 2026 (supplied PDF)
- [DD Form 1380, JUL 2025](https://www.esd.whs.mil/Portals/54/Documents/DD/forms/dd/dd1380.pdf) (supplied PDF)
- [DD Form 1380 instructions, July 2025](https://jts.health.mil/assets/docs/forms/DD_form_1380_TCCC_Card_Instructions.pdf)
- [DOT&E report on JOMIS, FY2025](https://www.dote.osd.mil/Portals/97/pub/reports/FY2025/dow/2025jomis.pdf)
- SimplR EHR `docs/modules/prehospital/PREHOSPITAL-PLAN.md`; `mh-tauri-crates` `CONTRACT.md`

Copies of the supplied PDFs and the form instructions are in `sources/`.
