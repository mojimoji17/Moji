# CEOS v3 Agent Brief

Generated from core/ceos.core.yaml. Do not edit.

Read this file first. Expand only what the task needs: the canonical source is
core/ceos.core.yaml, the machine payload is generated/ceos.facts.json, and the
conformance runner is checks/run_checks.py.

## Operating protocol

1. Classify the change as always, feature, or structural.
2. For feature and structural work, load the referenced specification from
   core/specs/SPEC-001.md and the acceptance oracle it names.
3. Execute only what the frozen specification describes.
4. Run checks/run_checks.py before reporting completion.
5. If a check fails, report the failing check id and stop. Do not work around it.
6. If no fact covers the situation, stop and escalate. Do not invent a rule.

## Rules that bind an agent

- **F-001** An agent may execute a change only when that change is specified in writing and frozen before execution begins.
- **F-002** An agent may execute a change only when the result is verifiable by machine checks against a fixed acceptance oracle.
- **F-003** An agent may execute a change only when the change can be reverted by a recorded rollback artifact.
- **F-004** An agent may not define the acceptance criteria that judge its own output.
- **F-022** A benchmark pass rate is not an acceptance criterion for real-world usefulness.

## Rules that bind the system

- **F-005** Every fact in the CEOS core is bound to at least one implemented and deterministic check.
- **F-006** The core file is the only writable source of CEOS rules and every human-facing view is generated from it.
- **F-007** Divergence between the core and a generated view blocks the merge.
- **F-008** Each fact states one assertion and one falsifier.
- **F-009** Every fact whose validity depends on model behaviour carries an expiry review date and an invalidation trigger.
- **F-010** The agent-facing payload is markdown with progressive disclosure and a machine-readable payload sits beside it.
- **F-011** Agent instruction artifacts are checked for stale path references on every change.
- **F-013** Every check runs deterministically in CI with no model in its loop.
- **F-014** A fact records intent and never records implementation detail.
- **F-015** The executable core binds every change at the always tier and binds new and structural work at the feature and structural tiers.
- **F-018** An external dependency is admitted only after registry verification recorded with a date.
- **F-019** A fact whose evidence has expired is suspended rather than assumed to hold.
- **F-020** Correctness is measured as defect persistence rather than first-pass pass rate.

## Enforcement index

- **CHK-001** Every fact is bound to at least one implemented check (owner: standard maintainer)
- **CHK-002** Every fact carries evidence with a valid level and a resolvable reference (owner: standard maintainer)
- **CHK-003** Every fact states one assertion within the atomicity budget (owner: standard maintainer)
- **CHK-004** Model-dependent facts carry an expiry date and an invalidation trigger (owner: standard maintainer)
- **CHK-005** Every declared check is implemented, deterministic, and has an owner (owner: standard maintainer)
- **CHK-006** Generated views are in sync with the core (owner: standard maintainer)
- **CHK-007** Every agent instruction artifact declared in the core exists (owner: standard maintainer)
- **CHK-008** No agent instruction artifact references a path that does not exist (owner: standard maintainer)
- **CHK-009** Every declared dependency carries a recent registry verification (owner: platform owner)
- **CHK-010** Every fact declares a known tier and tier obligations are consistent (owner: standard maintainer)
- **CHK-011** Facts in specification tiers reference an existing specification artifact (owner: standard maintainer)
- **CHK-012** Facts in specification tiers reference an existing acceptance oracle (owner: standard maintainer)
- **CHK-013** Facts that require reversibility reference an existing rollback artifact (owner: standard maintainer)
- **CHK-014** Every measurement fact defines its measurement point and stratum (owner: standard maintainer)
- **CHK-015** Facts that depend on human upkeep declare an owner and a maintenance interval (owner: standard maintainer)
- **CHK-016** The maintenance cost of the standard itself is enumerated in the budget (owner: standard maintainer)
- **CHK-017** The agent payload and the machine payload are both generated from the core (owner: standard maintainer)
- **CHK-018** No fact is active past its evidence review date (owner: standard maintainer)
