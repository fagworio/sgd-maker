#!/usr/bin/env python3
"""Validate the root Cargo workspace and documentation architecture contracts."""

from __future__ import annotations

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
EXPECTED_PATH_DEPENDENCIES = {
    "sgd-maker": {"sgd-maker-project-core"},
    "sgd-maker-project-core": set(),
    "sgd-maker-mcp": {
        "sgd-maker-narrative-memory",
        "sgd-maker-project-core",
        "sgd-maker-transaction-store",
    },
    "sgd-maker-narrative-memory": {"sgd-maker-project-core"},
    "sgd-maker-transaction-store": {"sgd-maker-project-core"},
    "sgd-maker-bridge": {"sgd-maker-project-core"},
}
REQUIRED_DOC_HEADINGS = (
    "## Objetivo e autoridade técnica",
    "## Arquitetura auditada",
    "## Regras de dependência e propriedade dos dados",
    "## Convenções de código e erros",
    "## Testes, evidências e estados",
    "## Protocolo multiagente e worktrees",
    "## Agendamento por dependências",
    "## Contrato de checkpoint",
    "## Verificações automatizadas",
)
REQUIRED_ADR_HEADINGS = (
    "## Estado",
    "## Contexto",
    "## Decisão",
    "## Consequências e gates",
)


def workspace_contract_issues(metadata: dict) -> list[str]:
    packages = metadata.get("packages", [])
    actual_names = {package.get("name", "") for package in packages}
    issues: list[str] = []
    expected_names = set(EXPECTED_PATH_DEPENDENCIES)
    if actual_names != expected_names:
        issues.append(
            "workspace package set mismatch: "
            f"expected {sorted(expected_names)}, got {sorted(actual_names)}"
        )

    for package in packages:
        name = package.get("name", "")
        actual_dependencies = {
            dependency.get("name", "")
            for dependency in package.get("dependencies", [])
            if dependency.get("path") is not None
        }
        expected_dependencies = EXPECTED_PATH_DEPENDENCIES.get(name)
        if expected_dependencies is None:
            continue
        if actual_dependencies != expected_dependencies:
            issues.append(
                f"{name} local dependency mismatch: expected "
                f"{sorted(expected_dependencies)}, got {sorted(actual_dependencies)}"
            )
    return issues


def document_contract_issues(root: pathlib.Path = ROOT) -> list[str]:
    agents = root / "AGENTS.md"
    standard = root / "docs/ENGINEERING_STANDARD.md"
    roadmap = root / "docs/ROADMAP_CONSOLIDADO.md"
    adr = root / "docs/adr/0029-architecture-boundaries-and-multiagent-continuity.md"
    workflow = root / ".github/workflows/ci.yml"
    dag_doc = root / "docs/DAG_SCHEDULING.md"
    dag_manifest = root / "docs/task-graph.json"
    dag_scheduler = root / "scripts/dag_scheduler.py"
    session_lock = root / "scripts/session_lock.py"
    issues: list[str] = []

    for path in (agents, standard, roadmap, adr, workflow, dag_doc, dag_manifest, dag_scheduler, session_lock):
        if not path.is_file():
            issues.append(f"required contract file is missing: {path.relative_to(root)}")

    if issues:
        return issues

    agents_text = agents.read_text(encoding="utf-8")
    standard_text = standard.read_text(encoding="utf-8")
    adr_text = adr.read_text(encoding="utf-8")
    workflow_text = workflow.read_text(encoding="utf-8")
    dag_text = dag_doc.read_text(encoding="utf-8")

    if "docs/ENGINEERING_STANDARD.md" not in agents_text:
        issues.append("AGENTS.md must reference docs/ENGINEERING_STANDARD.md")
    if "docs/ROADMAP_CONSOLIDADO.md" not in agents_text:
        issues.append("AGENTS.md must reference docs/ROADMAP_CONSOLIDADO.md")
    if "docs/DAG_SCHEDULING.md" not in agents_text or "docs/task-graph.json" not in agents_text:
        issues.append("AGENTS.md must reference the DAG scheduling policy and task manifest")
    if "scripts/session_lock.py" not in dag_text or "hold-bundle" not in dag_text:
        issues.append("DAG policy must preserve the existing session lock protocol")
    try:
        from dag_scheduler import load_tasks

        load_tasks(dag_manifest)
    except (ImportError, OSError, json.JSONDecodeError, ValueError) as error:
        issues.append(f"DAG task manifest is invalid: {error}")
    for heading in REQUIRED_DOC_HEADINGS:
        if heading not in standard_text:
            issues.append(f"engineering standard is missing heading: {heading}")
    for heading in REQUIRED_ADR_HEADINGS:
        if heading not in adr_text:
            issues.append(f"ADR 0029 is missing heading: {heading}")
    if "python3 scripts/verify_architecture_contracts.py" not in workflow_text:
        issues.append("CI must run scripts/verify_architecture_contracts.py")
    return issues


def load_workspace_metadata(root: pathlib.Path = ROOT) -> dict:
    completed = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(completed.stdout)


def main() -> int:
    try:
        issues = workspace_contract_issues(load_workspace_metadata())
        issues.extend(document_contract_issues())
    except (OSError, subprocess.CalledProcessError, json.JSONDecodeError) as error:
        print(f"architecture contract check could not run: {error}", file=sys.stderr)
        return 2

    if issues:
        print("architecture contract violations:", file=sys.stderr)
        for issue in issues:
            print(f"- {issue}", file=sys.stderr)
        return 1

    print("architecture contracts: PASS (6 root crates, dependency direction, docs, ADR and CI hook)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
