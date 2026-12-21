# Security policy

TacCare handles casualty records. We take reports about it seriously.

## Reporting a vulnerability

**Do not open a public issue.** Use GitHub's private reporting instead: the
**Security** tab of this repository, then **Report a vulnerability**. Only the
maintainers at MicroHealth LLC can see it.

Please include what you found, how to reproduce it, and what an attacker could do
with it. We aim to answer within 5 working days and to agree a disclosure date with
you before anything is published.

## What is in scope

- The Android and iPhone app built from this repository
- Encrypted storage, PIN and biometric unlock, emergency wipe (`crates/store`)
- Phone-to-phone hand-off (`crates/link`)
- FHIR sync (`crates/sync`)
- The release workflow and the APKs it publishes

## Supported versions

Only the latest release gets fixes. TacCare is in development and is not cleared
for use on real patients.

## Never put real patient data in an issue

Use made-up patients in screenshots, logs and test files. A report that contains
real health information or personal data will be deleted.
