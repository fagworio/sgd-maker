import pathlib
import unittest

import verify_architecture_contracts as contracts


class ArchitectureContractTests(unittest.TestCase):
    def test_expected_root_workspace_graph_passes(self):
        packages = [
            {"name": name, "dependencies": [{"name": dep, "path": f"../{dep}"} for dep in deps]}
            for name, deps in contracts.EXPECTED_PATH_DEPENDENCIES.items()
        ]
        self.assertEqual(contracts.workspace_contract_issues({"packages": packages}), [])

    def test_project_core_cannot_depend_on_another_local_crate(self):
        packages = [
            {
                "name": "sgd-maker-project-core",
                "dependencies": [{"name": "sgd-maker-mcp", "path": "../mcp-server"}],
            }
        ]
        issues = contracts.workspace_contract_issues({"packages": packages})
        self.assertTrue(any("sgd-maker-project-core local dependency mismatch" in issue for issue in issues))

    def test_new_root_crate_requires_an_explicit_contract_update(self):
        packages = [
            {"name": name, "dependencies": []}
            for name in (*contracts.EXPECTED_PATH_DEPENDENCIES, "sgd-maker-new-crate")
        ]
        issues = contracts.workspace_contract_issues({"packages": packages})
        self.assertTrue(any("workspace package set mismatch" in issue for issue in issues))

    def test_repository_documents_and_ci_implement_the_contract(self):
        self.assertEqual(contracts.document_contract_issues(pathlib.Path(__file__).resolve().parents[1]), [])


if __name__ == "__main__":
    unittest.main()
