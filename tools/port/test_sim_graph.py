"""Check the source graph with python -I tools/port/test_sim_graph.py."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sim_graph as graph  # noqa: E402


class UnitLayout(unittest.TestCase):
    def test_explicit_roots_and_implicit_children_share_their_rust_paths(self):
        with tempfile.TemporaryDirectory() as folder:
            src = Path(folder)
            units = src / "units"
            parent = units / "driver" / "engine"
            parent.mkdir(parents=True)
            (src / "lib.rs").write_text("pub mod units;\n", encoding="utf-8")
            (units / "mod.rs").write_text(
                '#[path = "driver/engine/mod.rs"]\npub mod engine;\n'
                '#[cfg(test)]\n#[path = "driver/probes.rs"]\nmod probes;\n', encoding="utf-8")
            (parent / "mod.rs").write_text('mod update;\n#[cfg(test)]\n#[path = "spec.rs"]\nmod tests;\n', encoding="utf-8")
            (parent / "update.rs").write_text("fn advance() {}\n", encoding="utf-8")
            (parent / "spec.rs").write_text("fn updates() {}\n", encoding="utf-8")
            (units / "driver/probes.rs").write_text("fn inspect() {}\n", encoding="utf-8")
            with patch.object(graph, "SRC", src), patch.object(graph, "ROOT", src):
                files = graph.load()
                self.assertEqual({tuple(f.module[1:]): f.is_test for f in files if len(f.module) > 1}, {
                    ("engine",): False, ("engine", "update"): False,
                    ("engine", "tests"): True, ("probes",): True,
                })
                self.assertEqual(graph.unit_folders(files), {"driver": [2, 4, 2, 5]})


if __name__ == "__main__":
    unittest.main()
