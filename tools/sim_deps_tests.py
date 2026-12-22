"""Run the ee_sim dependency guard on small offline Cargo graphs, without compiling."""
import contextlib
import io
import json
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import rust_build


class SimulationDependencies(unittest.TestCase):
    def check(self, sim="", base="", game="", lua=""):
        with tempfile.TemporaryDirectory() as directory, mock.patch.dict(os.environ, CARGO_NET_OFFLINE="true"):
            root = pathlib.Path(directory)
            (root / "Cargo.toml").write_text('[workspace]\nmembers = ["crates/*"]\nresolver = "2"\n')
            for name, deps in [("ee_sim", sim), ("ee_base", base), ("ee_game", game), ("ee_lua", lua),
                               ("future_ui", "")]:
                crate = root / "crates" / name
                (crate / "src").mkdir(parents=True)
                (crate / "src/lib.rs").touch()
                (crate / "Cargo.toml").write_text(
                    f'[package]\nname = "{name}"\nversion = "0.1.0"\nedition = "2021"\n{deps}\n')
            subprocess.run([rust_build.cargo(), "generate-lockfile"], cwd=root, check=True)
            output = io.StringIO()
            with mock.patch.object(rust_build, "RUST", root), contextlib.redirect_stdout(output), \
                    contextlib.redirect_stderr(output):
                code = rust_build.sim_dependencies()
            return code, output.getvalue()

    def test_native_vm_is_allowed_but_cannot_import_the_game(self):
        dep = '[dependencies]\nee_lua = {path = "../ee_lua"}'
        code, log = self.check(dep)
        self.assertEqual(code, 0, log)
        code, log = self.check(dep, lua='[dependencies]\nee_game = {path = "../ee_game"}')
        self.assertEqual(code, 1, log)
        self.assertIn("ee_sim -> ee_lua -> ee_game", log)

    def test_direct_dependency(self):
        code, log = self.check('[dependencies]\nee_game = {path = "../ee_game"}')
        self.assertEqual(code, 1)
        self.assertIn("ee_sim -> ee_game", log)

    def test_indirect_renamed_target_specific_build_dependency(self):
        code, log = self.check('[dependencies]\nee_base = {path = "../ee_base"}', """
[target.'cfg(windows)'.build-dependencies]
renderer = {package = "future_ui", path = "../future_ui"}
""")
        self.assertEqual(code, 1)
        self.assertIn("ee_sim -> ee_base -> future_ui", log)

    def test_dev_and_downstream_only_features_are_excluded(self):
        code, log = self.check("""
[dependencies]
ee_base = {path = "../ee_base"}
[dev-dependencies]
future_ui = {path = "../future_ui"}
""", """
[dependencies]
future_ui = {path = "../future_ui", optional = true}
""", """
[dependencies]
ee_base = {path = "../ee_base", features = ["future_ui"]}
""")
        self.assertEqual(code, 0, log)
        self.assertNotIn("future_ui", log)

    def test_platform_report_does_not_exempt_excluded_packages(self):
        metadata = json.dumps({"workspace_members": ["sim", "base"], "packages": [
            {"name": "ee_sim", "id": "sim"}, {"name": "ee_base", "id": "base"}]})
        graph = "0|ee_sim v1\n1|ee_base v1\n2|winit v1\n"
        for extra, expected in [("", 0), ("3|tokio v1\n", 1)]:
            log = io.StringIO()
            with mock.patch.object(subprocess, "check_output", side_effect=[metadata, graph + extra]), \
                    contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
                self.assertEqual(rust_build.sim_dependencies(), expected)
            self.assertIn("informational): winit", log.getvalue())
            if extra:
                self.assertIn("ee_sim -> ee_base -> winit -> tokio", log.getvalue())

    def test_simulation_consumes_model_records_without_the_decoder(self):
        metadata = json.dumps({"workspace_members": ["sim", "models"], "packages": [
            {"name": "ee_sim", "id": "sim"}, {"name": "ee_models", "id": "models"}]})
        graph = "0|ee_sim v1\n1|ee_models v1\n"
        for extra in ["", "gltf", "serde_json"]:
            log = io.StringIO()
            tree = graph + (f"2|{extra} v1\n" if extra else "")
            with mock.patch.object(subprocess, "check_output", side_effect=[metadata, tree]), \
                    contextlib.redirect_stdout(log), contextlib.redirect_stderr(log):
                self.assertEqual(rust_build.sim_dependencies(), 1 if extra else 0)
            if extra:
                self.assertIn(f"ee_sim -> ee_models -> {extra}", log.getvalue())

    def test_invalid_graph_cannot_pass(self):
        for tree in ["", "0|ee_game v1", "0|ee_sim v1\n2|ee_base v1", "0|ee_sim v1\nnew format"]:
            with self.subTest(tree=tree), self.assertRaises(ValueError):
                list(rust_build.sim_dependency_paths(tree))

    def test_gate_stops_before_builds(self):
        with mock.patch.object(rust_build, "sim_dependencies", return_value=1), \
                mock.patch.object(rust_build, "run_cargo") as build:
            with self.assertRaisesRegex(SystemExit, "sim-deps failed"):
                rust_build.gate()
            build.assert_not_called()


if __name__ == "__main__":
    unittest.main()
