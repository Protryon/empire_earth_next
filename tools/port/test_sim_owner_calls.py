"""Run with python -I tools/port/test_sim_owner_calls.py and the repository rustc."""
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

scan = runpy.run_path(str(Path(__file__).with_name("sim_owner_calls.py")))


class OwnerCalls(unittest.TestCase):
    def instrument(self, path):
        return scan["instrument"](path.parent, (("lib.rs", *scan["DIRECT"][1:]),))

    def test_unit_sources_across_folder_moves(self):
        locate = scan["unit_source"]
        with tempfile.TemporaryDirectory(dir=".") as folder:
            root = Path(folder)
            paths = ("units/step.rs", "units/players/player/mod.rs", "units/players/player/queries.rs",
                     "units/goals/goal_spec.rs", "world/game_hooks.rs")
            for path in paths:
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).touch()
            old = ("units/step.rs", "units/player.rs", "units/player/queries.rs", "units/goal_spec.rs",
                   "world/game_hooks.rs")
            self.assertEqual(tuple(locate(root, path) for path in old), paths)
            self.assertEqual(locate(root, "units/absent.rs"), "units/absent.rs")
            (root / "units/goals/player.rs").touch()
            with self.assertRaisesRegex(ValueError, "ambiguous unit probe"):
                locate(root, "units/player.rs")

    def test_step_modes_are_distinct(self):
        methods = scan["step_methods"]
        owner = "pub(crate) fn for_owner<R>("
        borrowed = "pub(crate) fn resolve("
        self.assertEqual(methods(owner), ("for_owner",))
        self.assertEqual(methods(borrowed), ("resolve",))
        self.assertEqual(methods(owner + "\n" + borrowed), ("for_owner", "resolve"))
        with self.assertRaises(ValueError):
            methods("fn resolve_mut(")

    def test_imports_are_not_calls(self):
        with tempfile.TemporaryDirectory(dir=".") as folder:
            path = Path(folder) / "lib.rs"
            path.write_text("pub(crate) use a::{\n    f as alias,\n};\nuse b::f; f();\nlet item = alias;\n")
            sites = [("lib.rs", line, col, "f") for line, col in [(2, 5), (4, 8), (4, 11), (5, 12)]]
            self.assertEqual(list(scan["without_imports"](path.parent, sites)), sites[2:])

    def test_resolution(self):
        # The two inspect calls have different columns. The unrelated
        # method, test-only call and mere type mentions must not count.
        source = """trait GameWorld {}
impl dyn GameWorld + '_ {
    pub fn inspect<R>(&self, value: R) -> R { value }
    pub fn update<R>(&self, value: R) -> R { self.edit_phase(value) }
    pub(crate) fn prepare_update<R>(&self, value: R) -> R { self.edit_phase(value) }
    pub(crate) fn draw_phase<R>(&self, value: R) -> R { self.edit_phase(value) }
    fn edit_phase<R>(&self, value: R) -> R { value }
}
struct Other;
impl Other { pub fn inspect(&self) {} }
fn play(a: &dyn GameWorld) {
    let alias = a;
    alias.inspect(0); a.inspect(false); Other.inspect();
    a
        .update(1);
    alias.prepare_update(42);
    a.draw_phase(9);
}
#[cfg(test)]
fn fixture(a: &dyn GameWorld) { a.update(3); }
"""
        with tempfile.TemporaryDirectory(dir=".") as folder:
            path = Path(folder) / "lib.rs"
            path.write_text(source, encoding="utf-8")
            labels = self.instrument(path)
            marked = scan["add_control"](path.parent, labels)
            cmd = ["rustc", "--crate-type=lib", "--emit=metadata", "--error-format=json", "lib.rs"]
            out = subprocess.run(cmd, cwd=folder, text=True, stderr=subprocess.PIPE, check=True)
            messages = [json.dumps({"reason": "compiler-message", "message": json.loads(line)})
                        for line in out.stderr.splitlines()]
        sites = scan["checked_sites"](messages + messages, marked, marked[-1])
        with self.assertRaisesRegex(ValueError, "control diagnostic"):
            scan["checked_sites"](messages, marked, "different_run")
        self.assertEqual(sites, [("lib.rs", 13, 11, "inspect"), ("lib.rs", 13, 25, "inspect"),
                                 ("lib.rs", 15, 10, "update"), ("lib.rs", 16, 11, "prepare_update"),
                                 ("lib.rs", 17, 7, "draw_phase")])

    def test_split_owner_impl_skips_the_borrowed_world_method_between_blocks(self):
        source = """#[cfg(test)]
impl dyn GameWorld + '_ {
    pub fn inspect() {}
    pub fn update() {}
}
impl crate::World {
    pub(crate) fn prepare_update() {}
}
impl dyn GameWorld + '_ {
    pub(crate) fn draw_phase() {}
}
"""
        with tempfile.TemporaryDirectory(dir=".") as folder:
            path = Path(folder) / "lib.rs"
            path.write_text(source)
            self.assertEqual(self.instrument(path), ["inspect", "update", "draw_phase"])
            marked = path.read_text().splitlines()
            self.assertEqual(len(marked), len(source.splitlines()))
            self.assertEqual(marked[6], "    pub(crate) fn prepare_update() {}")
            self.assertIn("ee-owner-draw_phase!", marked[9])
            path.write_text(source + source)
            with self.assertRaisesRegex(ValueError, "expected 1 declarations of inspect"):
                self.instrument(path)

    def test_direct_only_probe_needs_no_helper_sources(self):
        with tempfile.TemporaryDirectory(dir=".") as folder:
            root = Path(folder)
            hooks = root / scan["HOOKS"]
            hooks.parent.mkdir()
            hooks.write_text("impl dyn GameWorld + '_ {\n    pub fn inspect() {}\n    pub fn update() {}\n}\n")
            probes = scan["probes_for"](root, True, False)
            self.assertEqual(scan["instrument"](root, probes), ["inspect", "update"])

    def test_physics_write_macro_counts_invocations(self):
        def diagnostic(line):
            caller = {"file_name": "air.rs", "line_start": line, "column_start": 8}
            span = {"is_primary": True, "file_name": "pm.rs", "line_start": 2, "column_start": 4,
                    "expansion": {"span": caller}}
            message = {"code": {"code": "deprecated"}, "level": "warning",
                       "message": "ee-owner-physics.write_cx!", "spans": [span]}
            return json.dumps({"reason": "compiler-message", "message": message})

        sites = scan["collect"]([diagnostic(8), diagnostic(9), diagnostic(8)], ["physics.write_cx"])
        self.assertEqual(sites, [("air.rs", 8, 8, "physics.write_cx"), ("air.rs", 9, 8, "physics.write_cx")])

    def test_scoped_private_boundary(self):
        with tempfile.TemporaryDirectory(dir=".") as folder:
            path = Path(folder) / "lib.rs"
            source = "impl Tick {\n    fn timer<R>() {}\n}\nimpl Other {\n    fn timer() {}\n}\n"
            path.write_text(source, encoding="utf-8")
            labels = scan["instrument"](path.parent, (("lib.rs", "impl Tick {", "tick", ("timer",)),))
            self.assertEqual(labels, ["tick.timer"])
            lines = path.read_text(encoding="utf-8").splitlines()
            self.assertIn("ee-owner-tick.timer!", lines[1])
            self.assertEqual(lines[4], "    fn timer() {}")

    def test_retired_methods_can_disappear_but_not_silently_change_visibility(self):
        with tempfile.TemporaryDirectory(dir=".") as folder:
            root = Path(folder)
            path = root / "lib.rs"
            probes = (("lib.rs", None, "cp", ("select", "notify")),)
            source = "pub(crate) fn notify() {}\n"
            path.write_text(source)
            self.assertEqual(scan["instrument"](root, probes), ["cp.notify"])
            path.write_text("pub(crate) fn select() {}\n" + source)
            self.assertEqual(scan["instrument"](root, probes), ["cp.select", "cp.notify"])
            path.write_text("fn select() {}\n" + source)
            with self.assertRaisesRegex(ValueError, "cp.select"):
                scan["instrument"](root, probes)

    def test_refuse_incomplete_instrumentation(self):
        with tempfile.TemporaryDirectory(dir=".") as folder:
            path = Path(folder) / "lib.rs"
            source = "impl dyn GameWorld + '_ {\n    pub fn inspect<R>() {}\n}\n"
            path.write_text(source, encoding="utf-8")
            with self.assertRaises(ValueError):
                self.instrument(path)
            self.assertEqual(path.read_text(encoding="utf-8"), source)


if __name__ == "__main__":
    unittest.main()
