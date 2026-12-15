# Unit roster format, version 1

This is the layout we ask units for. The app also accepts files that vary from it.

| File | Use |
|---|---|
| `roster-template.xlsx` | Blank template to send to units, with instructions and drop-down lists |
| `roster-template.csv` | The same columns for systems that export CSV |
| `roster-example.xlsx` | Filled example, fictitious people |
| `test-samples/` | Files for testing the parser, fictitious people |

## 1. The columns

One row per person, header in row 1. Column order does not matter.

| Column | Required | Format | Used for |
|---|---|---|---|
| Last Name | Yes | Text | Search, card |
| First Name | Yes | Text | Search, card, battle roster number |
| MI | | One letter | Telling people apart |
| Rank | | SSG, HM2, CPT... | Display |
| Service | | USA, USAF, USCG, USN, USMC, USSF, US CIV, NON US | Card |
| Unit | | Text | Card, filtering |
| Sex | | M or F | Card |
| DoD ID | Recommended | 10 digits | Matching scanned IDs, finding duplicates |
| Last 4 | Recommended | 4 digits | Card, battle roster number |
| Blood Type | | O+, O-, A+, A-, B+, B-, AB+, AB- | Display, labeled "from roster" |
| Allergies | | NKDA, or a list separated by semicolons. Blank means unknown. | Card, after confirmation |
| Weight (lb) | | Number | Burn fluid and weight-based dose reference |
| Low Titer O | | Y or N | Finding blood donors |
| Titer Date | | YYYY-MM-DD | Whether the titer is current |

The DD 1380 instructions do not list USSF as a service abbreviation. The template includes it so those members can be recorded; confirm how it should print.

The file is CUI when filled in. Never include full Social Security numbers.

## 2. Variations the app handles by itself

| Varies | Examples accepted |
|---|---|
| Column names | Last, LNAME, Surname; EDIPI, DoD ID Number, DODID; Grade, Pay Grade; BT, Blood, ABO/Rh; SSN4, L4; Allergy, Drug Allergies; Branch, Component; Gender |
| Column order, extra columns | Any order. Unknown columns are ignored and listed. |
| Combined name | "SMITH, JOHN A", "SSG Smith, John", "John A. Smith" |
| Title rows, blank rows, totals, row numbers | Skipped |
| No header row | Columns recognized by what is in them |
| Several sheets | The sheet that looks most like a roster is chosen; others are offered |
| Blood type | "O POS", "O Positive", "Opos", "O +" |
| Sex, service | Male, Female; Army, Navy, Marines, Air Force, Coast Guard, Space Force |
| No allergies | NKDA, NKA, "None known" |
| Allergy lists | Separated by comma, semicolon or slash |
| CSV details | Comma, tab or semicolon; UTF-8 or Windows encoding |

## 3. What it flags instead of fixing

| Found | What happens |
|---|---|
| Blood type "0+" (zero) | Suggests O+, waits for a tap |
| Blood type "A" with no + or - | Left blank, flagged |
| DoD ID not 10 digits, or damaged by Excel ("9.9999E+09") | Left blank, flagged |
| Last 4 with three digits ("516") | Suggests "0516", because Excel drops leading zeros; waits for a tap |
| Full SSN | Cut to the last four at once; the rest is never saved |
| Same DoD ID twice | Both shown side by side; the user picks |
| Unclear allergy ("?") | Left as "not recorded", flagged |
| "None" as an allergy | Suggests NKDA, waits for a tap |
| Pay grade instead of rank ("E-6") | Kept as written; not turned into a rank |
| Name that cannot be split with confidence | Suggests a split, waits for a tap |

A flagged field never stops the person from loading. It loads blank.

## 4. How parsing works

1. Read the file into rows on the phone.
2. Find the header, or decide there is none.
3. Score each column on its name and on how many of its values fit the expected pattern.
4. Accept clear winners. If two columns tie, or a column scores poorly, ask with a single tap: "Is this DoD ID?"
5. Clean the values, then apply section 3.
6. Show the review screen.
7. Remember the mapping for that layout.

Steps 1 to 7 use fixed rules. Gemma is tried only when step 3 fails for the whole file, and only to suggest which column is which.

## 5. Test samples

| File | Must produce |
|---|---|
| `0-exact-format.csv` | 4 people, nothing flagged. Diaz has no allergy recorded. |
| `1-other-names-and-order.csv` | The same 4 people, unit "B Co", ranks kept as pay grades, "Shoe Size" ignored, nothing flagged |
| `2-no-header-combined-name.csv` | The same 4 people with rank split from name; title and date rows skipped; no last four, service or sex |
| `3-problems.csv` | 5 rows found, 5 needing a check. Full SSN cut to 0417. Diaz shown as a duplicate with conflicting blood types. Total row skipped. |

Add every real layout that fails to this set, with the names replaced.
