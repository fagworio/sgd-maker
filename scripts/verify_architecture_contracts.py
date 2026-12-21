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
    md_package_workflow = root / ".github/workflows/md-package.yml"
    issues: list[str] = []

    for path in (agents, standard, roadmap, adr, workflow, md_package_workflow):
        if not path.is_file():
            issues.append(f"required contract file is missing: {path.relative_to(root)}")

    if issues:
        return issues

    agents_text = agents.read_text(encoding="utf-8")
    standard_text = standard.read_text(encoding="utf-8")
    adr_text = adr.read_text(encoding="utf-8")
    workflow_text = workflow.read_text(encoding="utf-8")
    md_package_workflow_text = md_package_workflow.read_text(encoding="utf-8")

    if "docs/ENGINEERING_STANDARD.md" not in agents_text:
        issues.append("AGENTS.md must reference docs/ENGINEERING_STANDARD.md")
    if "docs/ROADMAP_CONSOLIDADO.md" not in agents_text:
        issues.append("AGENTS.md must reference docs/ROADMAP_CONSOLIDADO.md")
    for heading in REQUIRED_DOC_HEADINGS:
        if heading not in standard_text:
            issues.append(f"engineering standard is missing heading: {heading}")
    for heading in REQUIRED_ADR_HEADINGS:
        if heading not in adr_text:
            issues.append(f"ADR 0029 is missing heading: {heading}")
    if "python3 scripts/verify_architecture_contracts.py" not in workflow_text:
        issues.append("CI must run scripts/verify_architecture_contracts.py")
    if "integrations/md-package/scripts/check-rust-c.sh" not in md_package_workflow_text:
        issues.append("MD package CI must run integrations/md-package/scripts/check-rust-c.sh")
    if "liblcf-0.8.1" not in md_package_workflow_text:
        issues.append("MD package CI must provision the Project Core lcf2xml dependency")
    if "LD_LIBRARY_PATH" not in md_package_workflow_text:
        issues.append("MD package CI must expose liblcf shared libraries to lcf2xml")
    for watched_path in (
        "crates/project-core/**",
        "fixtures/ci/minimal-lcf/**",
        "integrations/md-package/**",
    ):
        if watched_path not in md_package_workflow_text:
            issues.append(f"MD package CI must watch {watched_path}")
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

    print("architecture contracts: PASS (6 root crates, dependency direction, docs, ADR and CI hooks)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
