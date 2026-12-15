# Connecting TacCare to SimplR EHR

**Status: blocked on a change in SimplR.** TacCare sends nothing to SimplR today, and says so in Settings. Found by reading the SimplR source on 15 December 2026; not tested against a running SimplR.

## The problem

`prehospital_sync` rebuilds each submitted resource as a plain `POST` with no `fullUrl`. `fhir_transaction` then gives every resource a random ID, and the response carries only a receipt, not the IDs. So:

1. References such as `urn:uuid:…` from a vital sign to its patient are never resolved. The entries would be stored attached to nobody.
2. Every sync of the same casualty would create another Patient and Encounter.
3. A voided or confirmed entry cannot update the copy already sent.

## What SimplR needs

1. In `prehospital_sync`, pass each resource's `fullUrl` through to the transaction. `fhir_transaction` already maps `urn:uuid:` references when it is present. Fixes 1 within one envelope.
2. Match on `identifier` (system `https://microhealthllc.com/taccare/id`) before inserting, and update the existing resource when found. Fixes 2 and 3 across envelopes.
3. Register phones as a supported device class. Only managed tablets are accepted now.
4. Agree which `meta.security` labels TacCare should apply. SimplR refuses a whole envelope if one resource has none.
5. Confirm R4 or R5. SimplR types its resources as R5; TacCare writes R4, and `MedicationAdministration` and `DocumentReference` differ between them.

A standard FHIR R4 endpoint with transactions and conditional updates would also do, with no adapter at all.
