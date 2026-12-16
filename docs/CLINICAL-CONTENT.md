# Clinical content: fields, pick lists and timers

Source: TCCC Guidelines, 01 May 2026 ("G", with section number; TFC = Tactical Field Care) and the DD Form 1380, JUL 2025, with its July 2025 instructions ("Card").

Rules:

- This content ships as versioned data, not code, so a guideline update does not need an app release.
- A clinician must review and sign each version before use. **This draft has not been reviewed.**
- Every list has "Other". Doses are quick picks for recording what was given, not orders.

## 1. What changed in 2026 that the app must reflect

Taken from the red text in the PDF.

| Change | Effect on the app |
|---|---|
| Moderate or severe TBI section rewritten (TFC 8): SpO2 goal 92% or higher, systolic above 100, EtCO2 35 to 45, hypertonic saline for herniation, neuro recheck every 5 to 10 minutes | TBI flag, pupils and posturing, hypertonic saline picks, recheck timer |
| Pill pack now includes suzetrigine (TFC 11) | "CWMP" records its three drugs |
| Esketamine 14 or 28 mg IN added | New quick pick |
| Ketamine repeat interval every 30 minutes as needed | Timer TMR-3 |
| AVPU documented on the card before ketamine | Prompt TMR-4 |
| Antibiotics are cefadroxil, cephalexin, ceftriaxone (TFC 12) | Replaces the moxifloxacin and ertapenem examples still printed on the JUL 2025 card |
| Eye trauma: ceftriaxone or cefadroxil (TFC 9) | Offered from the eye region |
| Hasty tourniquet replaced by applying a second to skin, then loosening the first (TFC 6a) | "Reapplied" event covers both steps |
| ASM and CLS should not convert a tourniquet after 2 hours without direction (TFC 6a) | Shown as a note on the timer for those roles |
| Disarm casualties given ketamine (TFC 11c) | Optional one-tap "disarmed" entry |

## 2. Card front

The JUL 2025 form was compared with JUN 2014. Every field and checkbox is the same. The differences are the edition date, the prescribing references and the CUI markings.

| Field | Input | Choices |
|---|---|---|
| Battle roster number | Automatic | First initial, last initial, last four |
| Evacuation | 3 buttons | Urgent, Priority, Routine |
| Name, last four | Roster, scan, voice, keypad | |
| Sex | 2 buttons | M, F |
| Date and time of injury | Automatic, editable | DD-MMM-YY; 24-hour, marked L or Z |
| Service | Buttons | USA, USAF, USCG, USN, USMC, US CIV, NON US. The instructions do not list Space Force; confirm how to record it. |
| Unit | Roster, or the medic's unit; editable | |
| Allergies | Roster (shown for confirmation), buttons, Other | NKDA, plus common drug allergies |
| Mechanism | Multi-select | Artillery, Blunt, Burn, Fall, Grenade, GSW, IED, Landmine, MVC, RPG, Other |
| Injury | Body tap | Front and back; burns as percentage |
| Tourniquets ×4 | One tap each | Type, time |
| Vitals, repeating | Keypads | Time, pulse rate and location, BP, RR, SpO2, AVPU, pain 0 to 10 |

## 3. Card back

| Field | Choices |
|---|---|
| C: Tourniquet | Extremity, Junctional, Truncal, with type |
| C: Dressing | Hemostatic, Pressure, Other, with type. Hemostatic picks: Combat Gauze (first choice), Celox Gauze, ChitoGauze, XStat, iTClamp (G TFC 3b) |
| A | Intact, NPA, CRIC, ET tube, SGA, with type |
| B | O2, needle decompression, chest tube, chest seal, with type |
| C: Fluid, Blood | Name, volume, route, time |
| Meds | Analgesic, Antibiotic, Other: name, dose, route, time |
| Other | Pill pack, eye shield R or L, splint, hypothermia prevention with type |
| Notes; first responder name and last four | Last two automatic |

Needle decompression also records side and site (5th intercostal space anterior axillary line, or 2nd intercostal space mid-clavicular line) and whether it worked (G TFC 5a).

## 4. Drug, fluid and blood quick picks

| Item | One-tap choices | Source |
|---|---|---|
| Pill pack (CWMP) | Acetaminophen 1000 to 1300 mg PO, meloxicam 15 mg PO, suzetrigine 100 mg PO (first dose) | TFC 11a |
| Ketamine, pain | 100 mg IM; 50 mg IN; 25 mg IV or IO over 1 minute | TFC 11b |
| Esketamine | 14 mg IN; 28 mg IN | TFC 11b |
| Ketamine, sedation (CPP roles) | 300 mg IM; weight-based IV or IO 1 to 2 mg/kg, entered as the amount given | TFC 13c |
| Midazolam (CPP roles) | 0.5 to 2 mg IV or IO, for emergence reaction | TFC 13c |
| Ondansetron | 4 mg ODT, IV, IO or IM | TFC 11c |
| TXA | 2 g IV or IO | TFC 6d |
| Calcium | 1 g IV or IO: gluconate 10% 30 ml, or chloride 10% 10 ml | TFC 6e |
| Cefadroxil | 1 g PO | TFC 12 |
| Cephalexin | 500 mg PO | TFC 12 |
| Ceftriaxone | 2 g IV, IO or IM (eye trauma lists IV or IM) | TFC 9, 12 |
| Hypertonic saline | 250 ml of 3% or 5%; 30 ml of 23.4%, IV or IO | TFC 8d |
| Blood | Cold-stored low-titer O whole blood; fresh low-titer O whole blood; plasma; RBC; platelets; dried plasma | TFC 6e |
| Burn fluids | Lactated Ringer's, normal saline, Hextend | TFC 15e |
| Fentanyl, morphine | Under "Other analgesic". Named on the card, not in the 2026 analgesia options. | Card |

Display rule: dose and unit always appear together. Ketamine IM and IN look different on screen because the doses differ by a factor of two.

## 5. Timers and thresholds

| Timer | Rule | Source |
|---|---|---|
| Tourniquet, 2 h | "Every effort" to convert in under 2 hours if criteria are met: not in shock, wound can be watched, not an amputation | TFC 6a |
| Tourniquet, 6 h | Do not remove after more than 6 hours without close monitoring and lab capability | TFC 6a |
| TXA, 3 h | Not later than 3 hours after injury | TFC 6d |
| Ketamine, esketamine | Repeat every 30 minutes as needed | TFC 11b |
| Calcium | After the first transfused product | TFC 6e |
| Hypertonic saline | Repeat at 20 minutes if no response, maximum 2 doses | TFC 8d |
| Neuro recheck | Every 5 to 10 minutes | TFC 8f |
| SpO2 highlight | Below 90%; below 92% with moderate or severe TBI | TFC 5 |

If time of injury is not recorded, the TXA chip reads "injury time?" rather than guessing.

## 6. MARCH-PAWS steps

| Step | Actions offered |
|---|---|
| M Massive hemorrhage | Limb, junctional or truncal tourniquet, wound packing, pressure dressing, iTClamp |
| A Airway | Intact, positioned, suction, NPA, SGA, cric, ET tube |
| R Respiration | Chest seal, needle decompression L or R, O2, bag-valve-mask, chest tube, finger thoracostomy |
| C Circulation | Radial pulse, IV, IO, pelvic binder, TXA, blood, calcium |
| H Hypothermia, head | Warming, insulation, TBI signs, pupils |
| P Pain | Pill pack, ketamine, esketamine |
| A Antibiotics | Cefadroxil, cephalexin, ceftriaxone |
| W Wounds | Dressing, eye shield and visual acuity, evisceration cover, burns |
| S Splinting | Splint, pulse recheck |

MARCH-PAWS is not spelled out in this PDF; its sections follow the same order. The letters match training and the SimplR EHR module.

Interventions with no box on the DD 1380 (pelvic binder, IV or IO access, conversion) print in Notes.

## 7. Voice vocabulary

A fixed word list turns speech into fields. No language model is involved, so the same words always give the same result.

| Pattern | Examples |
|---|---|
| Intervention + side + region + time | "tourniquet right leg fourteen thirty-two", "TQ left arm now", "chest seal right" |
| Drug + dose + route | "ketamine fifty IN", "TXA two grams IV" |
| Vital + number | "pulse one-twenty", "BP ninety over sixty", "sats ninety-four" |
| State | "responds to voice", "pain seven", "urgent" |
| Correction | "scratch that", "correction, left leg" |
| Casualty | "next casualty", "casualty two" |

- With no time spoken, the entry uses the moment of speech.
- A side-less limb ("tourniquet on the leg") asks R or L. It is never guessed.
- An unusual value ("ketamine five hundred") stays amber and is enlarged. It is not changed.

## 8. Open clinical questions

1. Supplement A, Triage in TCCC, is cited by the guidelines but is not in the PDF. It is needed before adding triage categories.
2. The card's drug examples (fentanyl, morphine, moxifloxacin, ertapenem) do not match the 2026 drug lists. Confirm that 2026 drugs lead the quick picks.
3. Terminology codes (SNOMED CT, RxNorm, LOINC) must each be verified. SimplR EHR lists TCCC-specific items as having no published code.
4. Confirm truncal tourniquet, SGA and finger thoracostomy wording by role.

## Next steps and evacuation category

The rules are in `crates/core/src/advice.rs`, one per entry with its guideline section, and the category table is in [AI.md](AI.md) section 4. Sources: TCCC Guidelines 01 May 2026, Supplement A (Triage in TCCC), Ranger Medic Handbook 2025 page 28. **A clinician has not reviewed them.**
