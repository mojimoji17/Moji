# CEOS v3 Fact Register

Generated from core/ceos.core.yaml. Do not edit.

| ID | Statement | Scope | Tier | Enforced by | Evidence | Review by |
|---|---|---|---|---|---|---|
| F-001 | An agent may execute a change only when that change is specified in writing and frozen before execution begins. | agent | structural | CHK-011 | E1 [26] Specification-first convergence with an AI coding agent | 2027-05-31 |
| F-002 | An agent may execute a change only when the result is verifiable by machine checks against a fixed acceptance oracle. | agent | structural | CHK-012 | E1 [26] Specification-first convergence with an AI coding agent | 2027-05-31 |
| F-003 | An agent may execute a change only when the change can be reverted by a recorded rollback artifact. | agent | structural | CHK-013 | E1 [26] Specification-first convergence with an AI coding agent | 2027-05-31 |
| F-004 | An agent may not define the acceptance criteria that judge its own output. | agent | feature | CHK-012 | E1 [26] Specification-first convergence with an AI coding agent | 2027-05-31 |
| F-005 | Every fact in the CEOS core is bound to at least one implemented and deterministic check. | system | always | CHK-001 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-006 | The core file is the only writable source of CEOS rules and every human-facing view is generated from it. | system | always | CHK-006 | E1 [26] Specification-first convergence with an AI coding agent | stable |
| F-007 | Divergence between the core and a generated view blocks the merge. | system | always | CHK-006 | E1 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-008 | Each fact states one assertion and one falsifier. | system | always | CHK-001, CHK-003 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-009 | Every fact whose validity depends on model behaviour carries an expiry review date and an invalidation trigger. | system | always | CHK-002, CHK-004 | E1 [1] Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity | stable |
| F-010 | The agent-facing payload is markdown with progressive disclosure and a machine-readable payload sits beside it. | system | always | CHK-017 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | 2027-05-31 |
| F-011 | Agent instruction artifacts are checked for stale path references on every change. | system | always | CHK-008 | E2 [29] Context Rot in AI-Assisted Software Development; E1 [28] When Instruction Files Go Stale: Documentation Debt and Hidden Cost in Coding Agents | 2027-05-31 |
| F-012 | A stale agent instruction artifact is corrected by a human rather than by the agent that discovered it. | human | always | CHK-007, CHK-015 | E1 [28] When Instruction Files Go Stale: Documentation Debt and Hidden Cost in Coding Agents | 2027-05-31 |
| F-013 | Every check runs deterministically in CI with no model in its loop. | system | always | CHK-005 | E1 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-014 | A fact records intent and never records implementation detail. | system | always | CHK-011 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-015 | The executable core binds every change at the always tier and binds new and structural work at the feature and structural tiers. | system | always | CHK-010 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-016 | The core is a shared team artifact rather than per-agent configuration. | human | always | CHK-015 | E2 [27] Spec-Driven Development as Prescribed and as Practiced | stable |
| F-017 | The cost of maintaining the executable core is budgeted explicitly alongside verification time. | human | always | CHK-016 | E1 [17] Balancing AI tensions: Moving from AI adoption to effective SDLC use; E1 [26] Specification-first convergence with an AI coding agent | stable |
| F-018 | An external dependency is admitted only after registry verification recorded with a date. | system | always | CHK-009 | E2 [24] We Have a Package for You! A Comprehensive Analysis of Package Hallucinations by Code Generating LLMs | stable |
| F-019 | A fact whose evidence has expired is suspended rather than assumed to hold. | system | always | CHK-002, CHK-018 | E1 [1] Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity; E1 [2] Late-2025 AI productivity uplift update | stable |
| F-020 | Correctness is measured as defect persistence rather than first-pass pass rate. | system | always | CHK-014 | E2 [25] Debt Behind the AI Boom: A Large-Scale Empirical Study of AI-Generated Code in the Wild | stable |
| F-021 | Machine review runs on the author side and human judgement is reserved for acceptance. | human | always | CHK-015 | E1 [17] Balancing AI tensions: Moving from AI adoption to effective SDLC use | 2027-05-31 |
| F-022 | A benchmark pass rate is not an acceptance criterion for real-world usefulness. | agent | feature | CHK-014 | E1 [4] Many SWE-bench-Passing PRs Would Not Be Merged into Main | stable |

## Falsifiers

- **F-001** — A frozen specification was not required for an agent change that later caused a defect.
- **F-002** — An agent change passed review while its acceptance oracle was absent or altered.
- **F-003** — An agent change was reverted without a pre-declared rollback artifact.
- **F-004** — Self-defined criteria were sufficient to accept an agent change that reviewers rejected.
- **F-005** — A fact was promoted into the core with no executable check behind it.
- **F-006** — A rule was edited in a generated view and the generator did not overwrite it.
- **F-007** — A stale generated view was merged without a blocking failure.
- **F-008** — A fact was found to assert more than one independently verifiable claim.
- **F-009** — A model-dependent fact stayed active past its review date without reassessment.
- **F-010** — The agent payload format was found to change what agents see relative to the canonical record.
- **F-011** — A stale instruction artifact was merged without a freshness failure.
- **F-012** — An agent repaired the underlying instruction artifact without human correction.
- **F-013** — A check required a model judgement or a network call to decide a pass or fail.
- **F-014** — Implementation detail inside a fact was found to decay faster than the intent it described.
- **F-015** — Specification obligation was applied to trivial changes and abandoned for structural ones.
- **F-016** — Individual benefit was observed while team benefit stayed absent.
- **F-017** — Maintenance cost of the standard appeared without appearing in any budget.
- **F-018** — A hallucinated or unverified package entered the dependency set.
- **F-019** — A superseded fact continued to be cited as current guidance.
- **F-020** — A change set passed on first run and still carried defects at ninety days.
- **F-021** — Reviewer load rose while defect detection at the author side stayed flat.
- **F-022** — A change was accepted on a benchmark result and rejected by maintainers.
