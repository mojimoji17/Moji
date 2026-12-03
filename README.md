# CEOS v3

Generated from core/ceos.core.yaml. Do not edit.

Commerce Engineering Operating Standard, version 3.

## Architecture

The standard is machine-first. core/ceos.core.yaml is the only writable source;
every other artifact is rendered from it and is regenerated, never edited.

    core/ceos.core.yaml      canonical source of truth
    core/evidence.yaml       evidence registry
    core/specs/              specification artifacts
    core/oracles/            acceptance oracles
    core/rollback/           rollback artifacts
    core/metrics.yaml        measurement definitions
    core/budget.yaml         maintenance cost budget
    checks/run_checks.py     conformance runner
    generator/generate.py    view generator
    generated/               rendered views

## What the core holds

22 facts, each stating one assertion, each bound to at least one
implemented deterministic check, each carrying its evidence and its falsifier.

## Running the conformance checks

    python3 checks/run_checks.py

The runner exits non-zero on the first failing rule, and the generated-view
check fails when any view drifts from the core, which is what makes the
standard self-verifying.

## Change protocol

1. Edit core/ceos.core.yaml only.
2. Run python3 generator/generate.py.
3. Run python3 checks/run_checks.py.
4. Open a pull request. A failing check blocks the merge.
