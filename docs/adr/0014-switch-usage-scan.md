# ADR 0014: Conservative switch-reference scan

- **Status:** accepted for read-only inspection; does not authorize writes.
- **Date:** 2026-12-15

## Context

R07-B04C needs an existing QA switch whose prior uses are understood before a
new NPC transaction can reference it. The switch inventory can contain unnamed
records, so a missing name is not evidence that a switch is unused. The
existing variable scanner already defines a conservative pattern for event
data, but did not inspect switch IDs.

## Decision

Add `switch_usage` to Project Core and the read-only MCP catalog. Reuse the same
LCF conversion, inspection snapshot, validation and bounded pagination as
`variable_usage`. Inspect explicit switch fields in converted LDB data, both
page switch conditions, and every numeric parameter in event commands from
LDB/LMU sources. Numeric matches are possible references, not proof of
semantic use. Unknown IDs and opaque parameters make the scan incomplete.

`no_references_found_in_complete_scan` is emitted only when the scanner covered
every converted LDB/LMU source, the semantic report is clean, all structural
audits pass without unknown chunks, and the project snapshot remains stable.
The scan does not cover extensions or code outside converted LCF data, does
not select a switch automatically, and never reserves or changes a switch.

## Consequences

- Authors can review possible references before selecting a QA switch.
- Conservative numeric matches can create false positives; this is preferred
  to treating a possibly used ID as free.
- A complete scan is evidence only for the converted LCF scope and cannot
  authorize staging, approval, apply or undo.
- The ordinary MCP stays read-only. Existing transaction confirmations and
  project-scope restrictions are unchanged.

## Verification

Rust tests cover both page switch conditions, explicit database switch fields,
numeric command parameters, missing IDs, opaque values, bounded arguments, and
incomplete structural audits. A separate read-only process smoke is required
to verify the rebuilt catalog and scan against the QA fixture; neither those
checks nor a clean scan homologate B04C Test Play behavior.
