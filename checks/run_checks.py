#!/usr/bin/env python3
"""CEOS v3 conformance checks.

Every check is deterministic: no model, no network, no heuristic judgement. The only
clock use is the explicit review-date comparison, which can be pinned with --today.

Exit code 0 means every rule in the core holds. Exit code 1 means at least one fails,
and a failing check blocks the merge.
"""
from __future__ import annotations

import argparse
import datetime as dt
import os
import re
import sys

import yaml

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "generator"))

LEVELS = {"E1", "E2", "E3", "E4"}
ALLOWED_TIER_KINDS = {"structural", "repo"}
REVIEW_WINDOW_DAYS = 180
DEPENDENCY_WINDOW_DAYS = 90
ATOMIC_MAX_WORDS = 30


def _load(root, rel):
    path = os.path.join(root, rel)
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as fh:
        return yaml.safe_load(fh)


class Ctx:
    def __init__(self, root, today):
        self.root = root
        self.today = today
        self.core = _load(root, "core/ceos.core.yaml") or {}
        self.evidence = (_load(root, "core/evidence.yaml") or {}).get("refs", {})
        self.specs = {s["id"]: s for s in (_load(root, "core/specs/index.yaml") or {}).get("specs", [])}
        self.oracles = {o["id"]: o for o in (_load(root, "core/oracles/index.yaml") or {}).get("oracles", [])}
        self.rollback = {r["id"]: r for r in (_load(root, "core/rollback/index.yaml") or {}).get("rollback", [])}
        self.metrics = {m["id"]: m for m in (_load(root, "core/metrics.yaml") or {}).get("metrics", [])}
        self.budget = (_load(root, "core/budget.yaml") or {}).get("budget", {})
        self.deps = (_load(root, "core/dependencies.yaml") or {}).get("dependencies", [])
        self.instructions = (_load(root, "core/instructions.yaml") or {}).get("agent_instruction_artifacts", [])
        self.facts = {f["id"]: f for f in self.core.get("facts", [])}
        self.checks = {c["id"]: c for c in self.core.get("checks", [])}


def _words(text):
    return len(re.findall(r"[A-Za-z0-9'\-]+", text))


def check_binding(ctx):
    problems = []
    bound = set()
    for cid, c in ctx.checks.items():
        for fid in c.get("verifies", []):
            bound.add(fid)
            if fid not in ctx.facts:
                problems.append(f"{cid} verifies unknown fact {fid}")
    for fid in ctx.facts:
        if fid not in bound:
            problems.append(f"fact {fid} is not bound to any check")
    return problems


def check_evidence(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        evs = f.get("evidence") or []
        if not evs:
            problems.append(f"{fid} carries no evidence")
            continue
        for ev in evs:
            if ev.get("level") not in LEVELS:
                problems.append(f"{fid} has invalid evidence level {ev.get('level')}")
            if ev.get("ref") not in ctx.evidence:
                problems.append(f"{fid} references unknown evidence ref {ev.get('ref')}")
    for ref in ctx.evidence:
        if ctx.evidence[ref].get("level") not in LEVELS:
            problems.append(f"evidence ref {ref} has invalid level")
        if not ctx.evidence[ref].get("url"):
            problems.append(f"evidence ref {ref} has no url")
    return problems


def check_atomicity(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        s = (f.get("statement") or "").strip()
        if not s.endswith("."):
            problems.append(f"{fid} statement does not end as a single sentence")
        if ";" in s:
            problems.append(f"{fid} statement joins two assertions")
        if len(re.findall(r"\.(?=\s)", s)) > 0:
            problems.append(f"{fid} statement contains more than one sentence")
        if _words(s) > ATOMIC_MAX_WORDS:
            problems.append(f"{fid} statement exceeds {ATOMIC_MAX_WORDS} words")
        fals = (f.get("falsifier") or "").strip()
        if not fals:
            problems.append(f"{fid} has no falsifier")
        elif _words(fals) > ATOMIC_MAX_WORDS:
            problems.append(f"{fid} falsifier exceeds {ATOMIC_MAX_WORDS} words")
    return problems


def check_expiry(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        exp = f.get("expiry")
        if not exp:
            problems.append(f"{fid} declares no expiry block")
            continue
        if exp.get("depends_on_model"):
            if not exp.get("trigger"):
                problems.append(f"{fid} is model dependent with no invalidation trigger")
            if not exp.get("review_by"):
                problems.append(f"{fid} is model dependent with no review date")
        elif exp.get("review_by"):
            problems.append(f"{fid} declares a review date without model dependence")
    return problems


def check_registry(ctx):
    problems = []
    for cid, c in ctx.checks.items():
        impl = c.get("implementation")
        if not impl or not hasattr(sys.modules[__name__], impl):
            problems.append(f"{cid} has no implementation named {impl}")
        if c.get("deterministic") is not True:
            problems.append(f"{cid} is not marked deterministic")
        if not c.get("owner"):
            problems.append(f"{cid} has no failure owner")
        if c.get("kind") not in ALLOWED_TIER_KINDS:
            problems.append(f"{cid} has unknown kind {c.get('kind')}")
    return problems


def check_generated_sync(ctx):
    import generate

    problems = []
    rendered = generate.render_all(generate.load_ctx(ctx.root), ctx.root)
    for rel, text in rendered.items():
        path = os.path.join(ctx.root, rel)
        if not os.path.exists(path):
            problems.append(f"{rel} is missing")
            continue
        with open(path, encoding="utf-8") as fh:
            if fh.read() != text:
                problems.append(f"{rel} has drifted from the core")
    return problems


def check_instruction_artifacts(ctx):
    problems = []
    for item in ctx.instructions:
        if not os.path.exists(os.path.join(ctx.root, item["path"])):
            problems.append(f"declared instruction artifact {item['path']} does not exist")
    return problems


def check_stale_paths(ctx):
    problems = []
    prefixes = sorted(
        d for d in os.listdir(ctx.root) if os.path.isdir(os.path.join(ctx.root, d)) and not d.startswith(".")
    )
    pattern = re.compile(r"(?<![A-Za-z0-9_./-])((?:" + "|".join(re.escape(p) for p in prefixes) + r")/[A-Za-z0-9_./-]+)")
    for item in ctx.instructions:
        path = os.path.join(ctx.root, item["path"])
        if not os.path.exists(path):
            continue
        with open(path, encoding="utf-8") as fh:
            text = fh.read()
        for token in set(pattern.findall(text)):
            token = token.rstrip(".,;:)")
            if not os.path.exists(os.path.join(ctx.root, token)):
                problems.append(f"{item['path']} references missing path {token}")
    return problems


def check_dependencies(ctx):
    problems = []
    for dep in ctx.deps:
        name = dep.get("name")
        if not name:
            problems.append("dependency entry without a name")
            continue
        stamp = dep.get("registry_verified_on")
        if not stamp:
            problems.append(f"dependency {name} has no registry verification date")
            continue
        try:
            verified = dt.date.fromisoformat(str(stamp))
        except ValueError:
            problems.append(f"dependency {name} has an unparsable verification date")
            continue
        age = (ctx.today - verified).days
        if age > DEPENDENCY_WINDOW_DAYS:
            problems.append(f"dependency {name} was last verified {age} days ago")
    return problems


def check_tiers(ctx):
    problems = []
    tiers = ctx.core.get("tiers", {})
    for fid, f in ctx.facts.items():
        tier = f.get("tier")
        if tier not in tiers:
            problems.append(f"{fid} declares unknown tier {tier}")
            continue
        if tiers[tier].get("requires_spec") and not f.get("spec_artifact"):
            problems.append(f"{fid} sits in tier {tier} without a specification artifact")
        if tiers[tier].get("requires_oracle") and not f.get("acceptance_oracle"):
            problems.append(f"{fid} sits in tier {tier} without an acceptance oracle")
    for name, spec in tiers.items():
        if not spec.get("applies_to"):
            problems.append(f"tier {name} has no scope statement")
    return problems


def check_spec_binding(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        sid = f.get("spec_artifact")
        if not sid:
            continue
        if sid not in ctx.specs:
            problems.append(f"{fid} references unknown specification {sid}")
            continue
        spec = ctx.specs[sid]
        if spec.get("status") != "active":
            problems.append(f"{fid} references inactive specification {sid}")
        spec_path = os.path.join(ctx.root, spec.get("path", ""))
        if not os.path.exists(spec_path):
            problems.append(f"specification artifact file for {sid} is missing")
    return problems


def check_oracle_binding(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        oid = f.get("acceptance_oracle")
        if not oid:
            continue
        if oid not in ctx.oracles:
            problems.append(f"{fid} references unknown acceptance oracle {oid}")
            continue
        oracle = ctx.oracles[oid]
        if oracle.get("kind") != "deterministic":
            problems.append(f"{fid} references non-deterministic oracle {oid}")
        for cid in oracle.get("checks", []):
            if cid not in ctx.checks:
                problems.append(f"oracle {oid} references unknown check {cid}")
    return problems


def check_rollback_binding(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        if f.get("tier") != "structural":
            continue
        rid = f.get("rollback_artifact")
        if not rid:
            problems.append(f"{fid} sits in the structural tier without a rollback artifact")
        elif rid not in ctx.rollback:
            problems.append(f"{fid} references unknown rollback artifact {rid}")
    return problems


def check_measurement_definitions(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        for mid in f.get("measures") or []:
            if mid not in ctx.metrics:
                problems.append(f"{fid} references unknown metric {mid}")
        if f.get("measures") and not f.get("stratum"):
            problems.append(f"{fid} measures a metric without declaring a stratum")
    for mid, m in ctx.metrics.items():
        if not m.get("definition") or not m.get("measurement_point") or not m.get("stratum"):
            problems.append(f"metric {mid} lacks definition, measurement point, or stratum")
        if m.get("source_fact") and m["source_fact"] not in ctx.facts:
            problems.append(f"metric {mid} references unknown fact {m.get('source_fact')}")
    return problems


def check_human_ownership(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        if f.get("scope") != "human":
            continue
        if not f.get("maintainer"):
            problems.append(f"{fid} depends on human upkeep but names no maintainer")
        if not f.get("maintenance_interval"):
            problems.append(f"{fid} depends on human upkeep but names no interval")
    return problems


def check_budget_enumeration(ctx):
    problems = []
    items = ctx.budget.get("items", [])
    required = ["specification", "check execution", "drift", "instruction", "review"]
    blob = " ".join(i.get("name", "").lower() for i in items)
    for token in required:
        if token not in blob:
            problems.append(f"the maintenance budget does not enumerate {token} cost")
    for i in items:
        if not i.get("owner") or not i.get("cadence"):
            problems.append(f"budget item {i.get('id')} lacks owner or cadence")
    return problems


def check_payload_format(ctx):
    problems = []
    views = ctx.core.get("generated_views", [])
    md = [v for v in views if v.endswith(".md") and "AGENT_BRIEF" in v]
    js = [v for v in views if v.endswith(".json")]
    if not md:
        problems.append("no markdown agent payload is declared")
    if not js:
        problems.append("no machine payload is declared")
    for v in views:
        if not os.path.exists(os.path.join(ctx.root, v)):
            problems.append(f"declared view {v} does not exist")
    return problems


def check_suspension(ctx):
    problems = []
    for fid, f in ctx.facts.items():
        exp = f.get("expiry") or {}
        review = exp.get("review_by")
        if not review:
            continue
        try:
            deadline = dt.date.fromisoformat(str(review))
        except ValueError:
            problems.append(f"{fid} has an unparsable review date")
            continue
        if ctx.today > deadline:
            problems.append(f"{fid} is past its evidence review date {review} and must be suspended")
    return problems


CHECKS = [
    ("CHK-001", "Every fact is bound to at least one implemented check", check_binding),
    ("CHK-002", "Every fact carries evidence with a valid level and a resolvable reference", check_evidence),
    ("CHK-003", "Every fact states one assertion within the atomicity budget", check_atomicity),
    ("CHK-004", "Model-dependent facts carry an expiry date and an invalidation trigger", check_expiry),
    ("CHK-005", "Every declared check is implemented, deterministic, and has an owner", check_registry),
    ("CHK-006", "Generated views are in sync with the core", check_generated_sync),
    ("CHK-007", "Every agent instruction artifact declared in the core exists", check_instruction_artifacts),
    ("CHK-008", "No agent instruction artifact references a path that does not exist", check_stale_paths),
    ("CHK-009", "Every declared dependency carries a recent registry verification", check_dependencies),
    ("CHK-010", "Every fact declares a known tier and tier obligations are consistent", check_tiers),
    ("CHK-011", "Facts in specification tiers reference an existing specification artifact", check_spec_binding),
    ("CHK-012", "Facts in specification tiers reference an existing acceptance oracle", check_oracle_binding),
    ("CHK-013", "Facts that require reversibility reference an existing rollback artifact", check_rollback_binding),
    ("CHK-014", "Every measurement fact defines its measurement point and stratum", check_measurement_definitions),
    ("CHK-015", "Facts that depend on human upkeep declare an owner and a maintenance interval", check_human_ownership),
    ("CHK-016", "The maintenance cost of the standard itself is enumerated in the budget", check_budget_enumeration),
    ("CHK-017", "The agent payload and the machine payload are both generated from the core", check_payload_format),
    ("CHK-018", "No fact is active past its evidence review date", check_suspension),
]


def main():
    ap = argparse.ArgumentParser(description="Run the CEOS v3 conformance checks.")
    ap.add_argument("--root", default=ROOT, help="repository root to check")
    ap.add_argument("--today", default=dt.date.today().isoformat(), help="pin the review date")
    ap.add_argument("--verbose", action="store_true")
    args = ap.parse_args()
    today = dt.date.fromisoformat(args.today)
    ctx = Ctx(args.root, today)
    failures = 0
    for cid, title, fn in CHECKS:
        try:
            problems = fn(ctx)
        except Exception as exc:  # a broken check is a failing check
            problems = [f"check raised {type(exc).__name__}: {exc}"]
        if problems:
            failures += 1
            print(f"FAIL {cid} {title}")
            for p in problems:
                print(f"       - {p}")
        else:
            print(f"PASS {cid} {title}")
    total = len(CHECKS)
    print(f"\n{total - failures}/{total} checks passed")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
