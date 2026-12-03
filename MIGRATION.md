# Migration: CEOS v2 to CEOS v3

This map is non-normative. The canonical rules are in core/ceos.core.yaml.

| CEOS v2 section | CEOS v3 facts | Change |
|---|---|---|
| 00 Project Physics | F-005, F-014 | Statement reduced to a falsifiable claim |
| 01 Project Intent | not applicable | Intent stays prose and stays outside the executable core |
| 02 Decision Graph | F-001, F-002, F-003, F-004, F-012 | Rank constraint replaced by specification, oracle, and rollback constraints |
| 03 Evolution Model | not applicable | Stage model stays prose |
| 04 AI Operating Model | F-002, F-004, F-011, F-018 | Inputs replaced by an acceptance oracle and registry verification |
| 05 Architecture Invariants | F-002, CHK-012 | Invariants become oracle-bound and machine-enforced |
| 06 Fitness Functions | F-020, F-022, M-001 to M-005 | Metrics gain definitions, measurement points, and strata |
| 07 Complexity Budget | F-017, B-001 to B-005 | One budget becomes two ledgers with the standard upkeep included |
| 08 Dependency Economy | F-018, CHK-009 | ROI rule becomes a dated registry check |
| 09 Decision Ledger | F-009, F-019, CHK-002 | Ledger gains evidence level, validity date, and invalidation trigger |
| 10 Quality OS | F-020 | Correctness restated as defect persistence |
| 11 Anti-Patterns | F-011, F-013, F-018, F-022 | Anti-patterns become executable facts |
| 12 Measurement System | F-020, F-021, F-022, M-001 to M-004 | Lead time and failure rate gain measurement points and strata |
| 13 Continuous Evolution | F-009, F-019, CHK-018 | Six-month cycle replaced by trigger-based expiry enforcement |
| 14 Evidence Expiry | F-009, F-019, CHK-004, CHK-018 | New section, enforced by the runner |
| 15 Verification Budget | F-017, F-021, B-001 to B-005 | New section, cost enumerated in the budget |
