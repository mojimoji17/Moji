#!/usr/bin/env python3
"""CEOS v3 view generator.

The core file is the only writable source. Every other artifact in this standard is
rendered from it. Rendering is deterministic: the same core always produces the same
bytes, which is what makes the drift check meaningful.
"""
from __future__ import annotations

import argparse
import json
import os
import sys

import yaml

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def _load(root, rel):
    with open(os.path.join(root, rel), encoding="utf-8") as fh:
        return yaml.safe_load(fh)


def load_ctx(root=ROOT):
    return {
        "core": _load(root, "core/ceos.core.yaml"),
        "evidence": _load(root, "core/evidence.yaml"),
        "specs": _load(root, "core/specs/index.yaml"),
        "oracles": _load(root, "core/oracles/index.yaml"),
        "metrics": _load(root, "core/metrics.yaml"),
        "budget": _load(root, "core/budget.yaml"),
        "deps": _load(root, "core/dependencies.yaml"),
        "instructions": _load(root, "core/instructions.yaml"),
    }


def _checks_by_fact(core):
    out = {}
    for c in core["checks"]:
        for fid in c.get("verifies", []):
            out.setdefault(fid, []).append(c["id"])
    return out


def _ev_str(fact, evidence):
    parts = []
    for ev in fact.get("evidence", []):
        ref = evidence["refs"].get(ev["ref"], {})
        parts.append(f"{ev['level']} [{ev['ref']}] {ref.get('title', '')}".strip())
    return "; ".join(parts)


def render_facts(ctx):
    core, evidence = ctx["core"], ctx["evidence"]
    bound = _checks_by_fact(core)
    lines = [
        "# CEOS v3 Fact Register",
        "",
        "Generated from core/ceos.core.yaml. Do not edit.",
        "",
        "| ID | Statement | Scope | Tier | Enforced by | Evidence | Review by |",
        "|---|---|---|---|---|---|---|",
    ]
    for f in core["facts"]:
        exp = f.get("expiry", {})
        review = exp.get("review_by") or "stable"
        lines.append(
            "| {id} | {s} | {sc} | {t} | {ck} | {ev} | {rv} |".format(
                id=f["id"],
                s=f["statement"],
                sc=f["scope"],
                t=f["tier"],
                ck=", ".join(sorted(bound.get(f["id"], []))),
                ev=_ev_str(f, evidence),
                rv=review,
            )
        )
    lines += ["", "## Falsifiers", ""]
    for f in core["facts"]:
        lines.append(f"- **{f['id']}** — {f['falsifier']}")
    lines.append("")
    return "\n".join(lines)


def render_human(ctx):
    core, evidence = ctx["core"], ctx["evidence"]
    bound = _checks_by_fact(core)
    lines = [
        "# CEOS v3 Human Guide",
        "",
        "Generated from core/ceos.core.yaml. Do not edit.",
        "",
        "This is the human reading of the standard. The machine reading lives in",
        "core/ceos.core.yaml and generated/ceos.facts.json, and both are authoritative.",
        "",
    ]
    scope_titles = {
        "system": "Rules about the standard itself",
        "agent": "Rules an agent must obey",
        "human": "Rules a human must own",
    }
    for scope in ("system", "agent", "human"):
        facts = [f for f in core["facts"] if f["scope"] == scope]
        lines += [f"## {scope_titles[scope]}", ""]
        for f in facts:
            exp = f.get("expiry", {})
            review = exp.get("review_by")
            lines.append(f"**{f['id']}** — {f['statement']}")
            meta = [
                f"tier {f['tier']}",
                f"checked by {', '.join(sorted(bound.get(f['id'], [])))}",
                f"evidence {_ev_str(f, evidence)}",
            ]
            if review:
                meta.append(f"review by {review}")
            lines.append(f"  - {'; '.join(meta)}")
            lines.append(f"  - falsifier: {f['falsifier']}")
            lines.append("")
    return "\n".join(lines)


def render_agent(ctx):
    core, evidence = ctx["core"], ctx["evidence"]
    bound = _checks_by_fact(core)
    lines = [
        "# CEOS v3 Agent Brief",
        "",
        "Generated from core/ceos.core.yaml. Do not edit.",
        "",
        "Read this file first. Expand only what the task needs: the canonical source is",
        "core/ceos.core.yaml, the machine payload is generated/ceos.facts.json, and the",
        "conformance runner is checks/run_checks.py.",
        "",
        "## Operating protocol",
        "",
        "1. Classify the change as always, feature, or structural.",
        "2. For feature and structural work, load the referenced specification from",
        "   core/specs/SPEC-001.md and the acceptance oracle it names.",
        "3. Execute only what the frozen specification describes.",
        "4. Run checks/run_checks.py before reporting completion.",
        "5. If a check fails, report the failing check id and stop. Do not work around it.",
        "6. If no fact covers the situation, stop and escalate. Do not invent a rule.",
        "",
        "## Rules that bind an agent",
        "",
    ]
    for f in core["facts"]:
        if f["scope"] != "agent":
            continue
        lines.append(f"- **{f['id']}** {f['statement']}")
    lines += ["", "## Rules that bind the system", ""]
    for f in core["facts"]:
        if f["scope"] != "system":
            continue
        lines.append(f"- **{f['id']}** {f['statement']}")
    lines += ["", "## Enforcement index", ""]
    for c in core["checks"]:
        lines.append(f"- **{c['id']}** {c['title']} (owner: {c['owner']})")
    lines.append("")
    return "\n".join(lines)


def render_evidence(ctx):
    evidence = ctx["evidence"]
    core = ctx["core"]
    used = {}
    for f in core["facts"]:
        for ev in f.get("evidence", []):
            used.setdefault(ev["ref"], []).append(f["id"])
    lines = [
        "# CEOS v3 Evidence Index",
        "",
        "Generated from core/evidence.yaml. Do not edit.",
        "",
        "| Ref | Level | Source | Date | Used by |",
        "|---|---|---|---|---|",
    ]
    for ref in sorted(evidence["refs"]):
        r = evidence["refs"][ref]
        lines.append(
            f"| {ref} | {r.get('level')} | [{r.get('title')}]({r.get('url')}) | {r.get('date')} | {', '.join(sorted(used.get(ref, [])))} |"
        )
    lines.append("")
    return "\n".join(lines)


def render_json(ctx):
    core, evidence = ctx["core"], ctx["evidence"]
    bound = _checks_by_fact(core)
    payload = {
        "version": core["version"],
        "canonical_source": core["canonical_source"],
        "tiers": core["tiers"],
        "facts": [
            {
                "id": f["id"],
                "statement": f["statement"],
                "kind": f["kind"],
                "scope": f["scope"],
                "tier": f["tier"],
                "evidence": f.get("evidence", []),
                "falsifier": f["falsifier"],
                "enforced_by": sorted(bound.get(f["id"], [])),
                "expiry": f.get("expiry", {}),
                "spec_artifact": f.get("spec_artifact"),
                "acceptance_oracle": f.get("acceptance_oracle"),
                "rollback_artifact": f.get("rollback_artifact"),
                "measures": f.get("measures"),
                "stratum": f.get("stratum"),
                "maintainer": f.get("maintainer"),
                "maintenance_interval": f.get("maintenance_interval"),
            }
            for f in core["facts"]
        ],
        "checks": core["checks"],
        "metrics": ctx["metrics"]["metrics"],
        "budget": ctx["budget"]["budget"],
    }
    return json.dumps(payload, indent=2, ensure_ascii=False) + "\n"


def render_readme(ctx):
    core = ctx["core"]
    facts = core["facts"]
    lines = [
        "# CEOS v3",
        "",
        "Generated from core/ceos.core.yaml. Do not edit.",
        "",
        "Commerce Engineering Operating Standard, version 3.",
        "",
        "## Architecture",
        "",
        "The standard is machine-first. core/ceos.core.yaml is the only writable source;",
        "every other artifact is rendered from it and is regenerated, never edited.",
        "",
        "    core/ceos.core.yaml      canonical source of truth",
        "    core/evidence.yaml       evidence registry",
        "    core/specs/              specification artifacts",
        "    core/oracles/            acceptance oracles",
        "    core/rollback/           rollback artifacts",
        "    core/metrics.yaml        measurement definitions",
        "    core/budget.yaml         maintenance cost budget",
        "    checks/run_checks.py     conformance runner",
        "    generator/generate.py    view generator",
        "    generated/               rendered views",
        "",
        "## What the core holds",
        "",
        f"{len(facts)} facts, each stating one assertion, each bound to at least one",
        "implemented deterministic check, each carrying its evidence and its falsifier.",
        "",
        "## Running the conformance checks",
        "",
        "    python3 checks/run_checks.py",
        "",
        "The runner exits non-zero on the first failing rule, and the generated-view",
        "check fails when any view drifts from the core, which is what makes the",
        "standard self-verifying.",
        "",
        "## Change protocol",
        "",
        "1. Edit core/ceos.core.yaml only.",
        "2. Run python3 generator/generate.py.",
        "3. Run python3 checks/run_checks.py.",
        "4. Open a pull request. A failing check blocks the merge.",
        "",
    ]
    return "\n".join(lines)


def render_agents_md(ctx):
    core = ctx["core"]
    lines = [
        "# AGENTS.md",
        "",
        "Generated from core/ceos.core.yaml. Do not edit.",
        "",
        "This repository contains CEOS v3, an executable engineering standard.",
        "",
        "- Start with generated/AGENT_BRIEF.md for the operating protocol.",
        "- The canonical rules are in core/ceos.core.yaml.",
        "- Run python3 checks/run_checks.py before claiming completion.",
        "- Do not edit anything under generated/ by hand; run the generator instead.",
        "",
    ]
    return "\n".join(lines)


RENDERERS = {
    "README.md": render_readme,
    "AGENTS.md": render_agents_md,
    "generated/FACTS.md": render_facts,
    "generated/HUMAN_GUIDE.md": render_human,
    "generated/AGENT_BRIEF.md": render_agent,
    "generated/EVIDENCE.md": render_evidence,
    "generated/ceos.facts.json": render_json,
}


def render_all(ctx, root=ROOT):
    return {rel: RENDERERS[rel](ctx) for rel in ctx["core"]["generated_views"]}


def write_all(ctx, root=ROOT):
    written = []
    for rel, text in render_all(ctx, root).items():
        path = os.path.join(root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(text)
        written.append(rel)
    return written


def main():
    ap = argparse.ArgumentParser(description="Render CEOS v3 views from the core.")
    ap.add_argument("--root", default=ROOT)
    ap.add_argument("--check", action="store_true", help="fail if rendered output differs from disk")
    args = ap.parse_args()
    ctx = load_ctx(args.root)
    if args.check:
        problems = []
        for rel, text in render_all(ctx, args.root).items():
            path = os.path.join(args.root, rel)
            if not os.path.exists(path):
                problems.append(f"{rel}: missing")
            elif open(path, encoding="utf-8").read() != text:
                problems.append(f"{rel}: differs from core")
        if problems:
            for p in problems:
                print("DRIFT " + p)
            return 1
        print("all views in sync with core")
        return 0
    written = write_all(ctx, args.root)
    for rel in written:
        print("rendered " + rel)
    return 0


if __name__ == "__main__":
    sys.exit(main())
