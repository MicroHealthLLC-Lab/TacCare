"""Cuts the TCCC Guidelines (pdftotext -layout) into passages for Chat.
python3 -I scripts/cut-guide.py text.txt > crates/guide/data/guide.txt
The three passages of Supplement A (Triage in TCCC) at the end of guide.txt were added by hand from books.allogy.com, word for word.
Only chooses where to cut. Every word of the guidelines between the first and last heading is kept, in order, and checked."""
import re, sys
raw = open(sys.argv[1], encoding="utf-8").read().replace("\f", "\n")
raw = raw[raw.index("Basic Management Plan for Care Under Fire"):raw.index("Committee on Tactical Combat Casualty Care (CoTCCC), 2025")]
lines = [l.strip() for l in raw.split("\n")]
lines = [l for l in lines if l and not re.fullmatch(r"(TCCC Guidelines 2026|\d{1,2})", l)]
# Join wrapped lines: a new one starts only at a list mark or a heading.
new = re.compile(r"(\d{1,2}\.|[a-i]\.|\(\d\)|[•§−\-]|NOTE|OR$|or$|AND$|\*|Basic Management|Principles of|Most combat casualties)(\s|$|:)")
out = []
for l in lines:
    l = re.sub(r"[-]", "•", l)
    if out and not new.match(l) and not l.startswith("•"): out[-1] += (" " if not out[-1].endswith("life-") else "") + l
    else: out.append(l)
text = "\n".join(re.sub(r"\s+", " ", l) for l in out)
# Where a passage starts, what it is called on screen, its place in the guidelines, and words people use for it.
U, F, T = "Care Under Fire", "Tactical Field Care", "Evacuation Care"
CUTS = [
 ("Basic Management Plan for Care Under Fire", U, "1-5", "Take cover, move the casualty", "shot at, firefight, drag, burning vehicle"),
 ("6. Stop life-threatening external hemorrhage if", U, "6", "Stop bleeding under fire", "tourniquet high and tight over uniform"),
 ("7. Airway management is generally best deferred", U, "7", "Airway waits until later", "airway under fire breathing while shooting "),
 ("Basic Management Plan for Tactical Field Care", F, "1-2", "Security and triage", "safe, perimeter, who first"),
 ("3. Massive Hemorrhage\n", F, "3a", "Tourniquet for heavy bleeding", "where do I put the tourniquet how high above the wound thigh blood pouring bleeding arm leg amputation where to put tourniquet second tourniquet"),
 ("b. For compressible (external) hemorrhage", F, "3b", "Packing a wound; junctional tourniquets", "how do I pack a wound where a tourniquet will not fit bleeding started again pack wound combat gauze groin armpit how long pressure"),
 ("c. For external hemorrhage of the head and neck", F, "3c", "iTClamp for head and neck bleeding", "neck wound scalp"),
 ("d. Perform initial assessment for hemorrhagic shock", F, "3d", "First look for shock", "signs of shock"),
 ("4. Airway Management\na. Assess", F, "4a-e", "Open the airway", "not breathing, choking, unconscious, recovery position, snoring, blood in mouth"),
 ("f. If the previous measures are unsuccessful, and", F, "4f", "Surgical airway (cric)", "cricothyroidotomy cannot open airway"),
 ("g. Frequently reassess SpO2", F, "4g-h", "Keep checking the airway; neck stabilization", "c-spine collar spine"),
 ("5. Respiration/Breathing\na. Assess", F, "5a(1)", "Signs of a tension pneumothorax", "collapsed lung trapped air trouble breathing chest"),
 ("2. Initial treatment of suspected tension", F, "5a(2)", "Needle decompression: how", "needle chest NDC where to put the needle what size gauge"),
 ("3. The NDC should be considered successful", F, "5a(3)", "Did the needle work?", "needle decompression worked hiss"),
 ("4. If the initial NDC fails", F, "5a(4-6)", "If the needle did not work, or it comes back", "second needle decompression again repeat"),
 ("b. All open and/or sucking chest wounds", F, "5b", "Chest seal for a sucking chest wound", "hole in chest burp seal vented"),
 ("c. Initiate pulse oximetry", F, "5c-f", "Oxygen level, oxygen, NPA and bag", "low oxygen saturation SpO2 nasopharyngeal airway nose airway BVM"),
 ("6. Circulation\na. Bleeding", F, "6a(1)", "Pelvic binder", "broken pelvis hips"),
 ("2. Reassess prior tourniquet application", F, "6a(2)", "Check the tourniquet again", "reposition remove tourniquet pulse below tourniquet"),
 ("3. Limb tourniquets and junctional tourniquets should be converted", F, "6a(3)", "Taking a tourniquet off (conversion)", "when can tourniquet come off how long can a tourniquet stay on loosen two hours six hours convert"),
 ("4. Expose and clearly mark all tourniquets", F, "6a(4)", "Write the time on the tourniquet", "mark tourniquet time"),
 ("b. Assess for hemorrhagic shock (altered", F, "6b", "Signs of shock", "how do I know if shock weak pulse confused"),
 ("c. IV/IO Access", F, "6c", "IV and IO access", "IV line needle size 18 gauge"),
 ("d. Tranexamic Acid (TXA)", F, "6d", "TXA", "tranexamic acid dose when bleeding drug three hours"),
 ("e. Fluid Resuscitation\n", F, "6e(1-3)", "Which fluid for shock", "blood whole blood plasma can they drink water fluids by mouth"),
 ("4. If in shock and blood products are available", F, "6e(4)", "Giving blood, and calcium", "transfusion how much blood calcium when to stop"),
 ("5. Given increased risk for a potentially lethal", F, "6e(5-8)", "Blood: safety, brain injury, shock coming back", "still in shock after two units unscreened blood Rh type shock recurs"),
 ("f. Refractory Shock", F, "6f", "Shock that does not get better", "not responding to fluids chest tube finger thoracostomy"),
 ("7. Hypothermia Prevention\n", F, "7", "Keep them warm", "cold hypothermia blanket wet clothes heat"),
 ("8. Traumatic Brain Injury:", F, "8a-b", "Head injury (TBI)", "brain injury concussion hit head cannot follow commands evacuation"),
 ("c. Reduce intracranial pressure", F, "8c", "Lower the pressure in the head", "raise head TBI position"),
 ("d. Identify and treat herniation", F, "8d", "Herniation", "one pupil bigger blown pupil hypertonic saline"),
 ("e. Penetrating TBI or open skull", F, "8e-f", "Open skull wound", "I can see his brain bullet in head skull fracture brain showing pack"),
 ("9. Penetrating Eye Trauma\n", F, "9", "Eye injury", "something stuck in the eye fragment eyeball antibiotic for eye eye shield eye hurt patch"),
 ("10. Monitoring\n", F, "10", "Monitoring", ""),
 ("11. Analgesia\na. Casualty can stay", F, "11a", "Pain: can still fight (pill pack)", "pain pills CWMP wound pack acetaminophen tylenol meloxicam suzetrigine dose"),
 ("b. Casualty cannot stay in the fight", F, "11b", "Pain: cannot fight (ketamine)", "ketamine dose strong pain esketamine how much"),
 ("c. Analgesia and sedation notes:", F, "11c", "Pain drugs: what to watch for", "take weapon away after ketamine disarm nausea vomiting ondansetron benzodiazepine breathing slow after ketamine opioid"),
 ("12. Antibiotics\n", F, "12", "Antibiotics", "cannot swallow open wound penetrating infection antibiotic which dose cefadroxil ceftriaxone cephalexin"),
 ("13. Inspect and dress known wounds.\na.", F, "13a-b", "Dress wounds; guts showing (evisceration)", "cover bandage wound belly open intestines bowel out stomach wound push back"),
 ("c. Sedation required (TCCC-Combat", F, "13c", "Sedation for procedures", "ketamine sedation midazolam"),
 ("14. Check for additional wounds.\n15. Burns.", F, "14-15d", "Burns: check and cover", "how do I dress burns arms chest burned skin face burn how big percent dressing"),
 ("e. Fluid resuscitation (USAISR", F, "15e", "Burn fluids (Rule of Ten)", "burns over twenty percent fluids burn IV fluid rate how much"),
 ("f. Analgesia in accordance", F, "15f-i", "Burns: pain, antibiotics, warmth", "burn pain"),
 ("16. Splint fractures and re-check pulses.\n17.", F, "16-17", "Splints; CPR", "broken leg broken arm splint before moving check after splinting not breathing chest compressions after blast broken bone no pulse heart stopped dead CPR compressions"),
 ("18. Communication.\na.", F, "18-19", "Talk, report, write it down", "call evacuation MIST 9-line radio document card"),
 ("20. Prepare for Evacuation", F, "20", "Get ready for evacuation", "before the helicopter comes litter straps package patient helicopter"),
 ("Principles of Tactical Evacuation Care", T, "1", "Handing over for evacuation", "tell the helicopter crew medevac casevac"),
 ("2. Massive Hemorrhage (same as", T, "2-15", "Care on the way; who needs oxygen", "oxygen during transport intubation"),
 ("16. Cardiopulmonary resuscitation (CPR) in TACEVAC", T, "16-18", "CPR and reports on the way", "CPR in helicopter"),
]
at = []
p = 0
for c in CUTS:
    i = text.find(c[0], p)
    if i < 0: sys.exit(f"not found: {c[0]!r}")
    at.append(i); p = i + 1
assert at[0] == 0
got = ""
for c, a, b in zip(CUTS, at, at[1:] + [len(text)]):
    body = text[a:b].strip("\n"); got += body
    print(f"@@{c[1]}|{c[2]}|{c[3]}|{c[4]}\n{body}")
squash = lambda s: re.sub(r"[\s•-]", "", s)
want = squash("".join(lines))
assert squash(got) == want, "words were lost"
print(f"{len(CUTS)} passages, {len(want)} letters, none lost", file=sys.stderr)
