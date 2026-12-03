# CEOS v3 Human Guide

Generated from core/ceos.core.yaml. Do not edit.

This is the human reading of the standard. The machine reading lives in
core/ceos.core.yaml and generated/ceos.facts.json, and both are authoritative.

## Rules about the standard itself

**F-005** — Every fact in the CEOS core is bound to at least one implemented and deterministic check.
  - tier always; checked by CHK-001; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: A fact was promoted into the core with no executable check behind it.

**F-006** — The core file is the only writable source of CEOS rules and every human-facing view is generated from it.
  - tier always; checked by CHK-006; evidence E1 [26] Specification-first convergence with an AI coding agent
  - falsifier: A rule was edited in a generated view and the generator did not overwrite it.

**F-007** — Divergence between the core and a generated view blocks the merge.
  - tier always; checked by CHK-006; evidence E1 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: A stale generated view was merged without a blocking failure.

**F-008** — Each fact states one assertion and one falsifier.
  - tier always; checked by CHK-001, CHK-003; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: A fact was found to assert more than one independently verifiable claim.

**F-009** — Every fact whose validity depends on model behaviour carries an expiry review date and an invalidation trigger.
  - tier always; checked by CHK-002, CHK-004; evidence E1 [1] Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity
  - falsifier: A model-dependent fact stayed active past its review date without reassessment.

**F-010** — The agent-facing payload is markdown with progressive disclosure and a machine-readable payload sits beside it.
  - tier always; checked by CHK-017; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced; review by 2027-05-31
  - falsifier: The agent payload format was found to change what agents see relative to the canonical record.

**F-011** — Agent instruction artifacts are checked for stale path references on every change.
  - tier always; checked by CHK-008; evidence E2 [29] Context Rot in AI-Assisted Software Development; E1 [28] When Instruction Files Go Stale: Documentation Debt and Hidden Cost in Coding Agents; review by 2027-05-31
  - falsifier: A stale instruction artifact was merged without a freshness failure.

**F-013** — Every check runs deterministically in CI with no model in its loop.
  - tier always; checked by CHK-005; evidence E1 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: A check required a model judgement or a network call to decide a pass or fail.

**F-014** — A fact records intent and never records implementation detail.
  - tier always; checked by CHK-011; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: Implementation detail inside a fact was found to decay faster than the intent it described.

**F-015** — The executable core binds every change at the always tier and binds new and structural work at the feature and structural tiers.
  - tier always; checked by CHK-010; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: Specification obligation was applied to trivial changes and abandoned for structural ones.

**F-018** — An external dependency is admitted only after registry verification recorded with a date.
  - tier always; checked by CHK-009; evidence E2 [24] We Have a Package for You! A Comprehensive Analysis of Package Hallucinations by Code Generating LLMs
  - falsifier: A hallucinated or unverified package entered the dependency set.

**F-019** — A fact whose evidence has expired is suspended rather than assumed to hold.
  - tier always; checked by CHK-002, CHK-018; evidence E1 [1] Measuring the Impact of Early-2025 AI on Experienced Open-Source Developer Productivity; E1 [2] Late-2025 AI productivity uplift update
  - falsifier: A superseded fact continued to be cited as current guidance.

**F-020** — Correctness is measured as defect persistence rather than first-pass pass rate.
  - tier always; checked by CHK-014; evidence E2 [25] Debt Behind the AI Boom: A Large-Scale Empirical Study of AI-Generated Code in the Wild
  - falsifier: A change set passed on first run and still carried defects at ninety days.

## Rules an agent must obey

**F-001** — An agent may execute a change only when that change is specified in writing and frozen before execution begins.
  - tier structural; checked by CHK-011; evidence E1 [26] Specification-first convergence with an AI coding agent; review by 2027-05-31
  - falsifier: A frozen specification was not required for an agent change that later caused a defect.

**F-002** — An agent may execute a change only when the result is verifiable by machine checks against a fixed acceptance oracle.
  - tier structural; checked by CHK-012; evidence E1 [26] Specification-first convergence with an AI coding agent; review by 2027-05-31
  - falsifier: An agent change passed review while its acceptance oracle was absent or altered.

**F-003** — An agent may execute a change only when the change can be reverted by a recorded rollback artifact.
  - tier structural; checked by CHK-013; evidence E1 [26] Specification-first convergence with an AI coding agent; review by 2027-05-31
  - falsifier: An agent change was reverted without a pre-declared rollback artifact.

**F-004** — An agent may not define the acceptance criteria that judge its own output.
  - tier feature; checked by CHK-012; evidence E1 [26] Specification-first convergence with an AI coding agent; review by 2027-05-31
  - falsifier: Self-defined criteria were sufficient to accept an agent change that reviewers rejected.

**F-022** — A benchmark pass rate is not an acceptance criterion for real-world usefulness.
  - tier feature; checked by CHK-014; evidence E1 [4] Many SWE-bench-Passing PRs Would Not Be Merged into Main
  - falsifier: A change was accepted on a benchmark result and rejected by maintainers.

## Rules a human must own

**F-012** — A stale agent instruction artifact is corrected by a human rather than by the agent that discovered it.
  - tier always; checked by CHK-007, CHK-015; evidence E1 [28] When Instruction Files Go Stale: Documentation Debt and Hidden Cost in Coding Agents; review by 2027-05-31
  - falsifier: An agent repaired the underlying instruction artifact without human correction.

**F-016** — The core is a shared team artifact rather than per-agent configuration.
  - tier always; checked by CHK-015; evidence E2 [27] Spec-Driven Development as Prescribed and as Practiced
  - falsifier: Individual benefit was observed while team benefit stayed absent.

**F-017** — The cost of maintaining the executable core is budgeted explicitly alongside verification time.
  - tier always; checked by CHK-016; evidence E1 [17] Balancing AI tensions: Moving from AI adoption to effective SDLC use; E1 [26] Specification-first convergence with an AI coding agent
  - falsifier: Maintenance cost of the standard appeared without appearing in any budget.

**F-021** — Machine review runs on the author side and human judgement is reserved for acceptance.
  - tier always; checked by CHK-015; evidence E1 [17] Balancing AI tensions: Moving from AI adoption to effective SDLC use; review by 2027-05-31
  - falsifier: Reviewer load rose while defect detection at the author side stayed flat.
