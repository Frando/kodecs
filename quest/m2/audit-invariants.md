# [L] Audit invariants

## Goal

Run the `invariants` audit: `quest audit invariants` prints what it checks, what each finding becomes, and how to plan its next run.

## Audit

- invariants

## Required

- [Code audit](/quest/m1/audit-code.md) - the audit runs after m1's audits, not after kodecs-h264's decoder, which m1 also holds
- [Tests audit](/quest/m1/audit-tests.md) - the same
