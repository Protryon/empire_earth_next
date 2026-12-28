"""Offline integrity checks for the head-to-head benchmark."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import duel
import pair


class DuelTests(unittest.TestCase):
    def test_control_is_identical_except_for_module_paths(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "pair"
            pair.prepare(out, None)
            self.assertFalse(json.loads((out / "sources.json").read_text())["changed"])
            for src in (out / "classic_lua").glob("*.lua"):
                copy = (out / "classic_alt" / src.name).read_bytes()
                self.assertNotIn(b"classic_lua.", copy)
                self.assertEqual(src.read_bytes(), copy.replace(b"classic_alt.", b"classic_lua."))
            original, candidate = json.loads((out / "ais.json").read_text())["ais"][-2:]
            for k in ("sees_all", "fills_garrison", "lobby_difficulties", "random", "classic"):
                self.assertEqual(original[k], candidate[k])

    def test_change_cannot_overwrite_incumbent(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "pair"
            src = Path(tmp) / "candidate"
            src.mkdir()
            (src / "main.lua").write_bytes(b'return require("classic_lua.army")')
            pair.prepare(out, src)
            self.assertEqual(json.loads((out / "sources.json").read_text())["changed"], ["main.lua"])
            self.assertEqual((out / "classic_alt/main.lua").read_bytes(), b'return require("classic_alt.army")')
            self.assertEqual((out / "classic_lua/main.lua").read_bytes(),
                             (pair.AI / "classic_lua/main.lua").read_bytes().replace(b"\r\n", b"\n"))

    def test_private_groups_only_in_selected_seat(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "candidate"
            (src / "lib").mkdir(parents=True)
            (src / "lib/groups.lua").write_text("return {}")
            for candidate, incumbent in [("classic_lua", "classic_alt"), ("classic_alt", "classic_lua")]:
                out = Path(tmp) / candidate
                pair.prepare(out, src, candidate)
                self.assertIn("trial_groups.lua", json.loads((out / "sources.json").read_text())["changed"])
                self.assertFalse((out / incumbent / "trial_groups.lua").exists())
                self.assertIn(b'require("lib.groups")', (out / incumbent / "army.lua").read_bytes())
                self.assertEqual((out / candidate / "trial_groups.lua").read_text(), "return {}")
                for name in ("army.lua", "sea.lua", "strategy.lua", "purchasing.lua"):
                    self.assertIn(f'require("{candidate}.trial_groups")'.encode(),
                                  (out / candidate / name).read_bytes())

    def test_navy_queries_use_the_library_of_the_right_seat(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "candidate"
            (src / "lib").mkdir(parents=True)
            (src / "lib/navy.lua").write_text("return {}")
            for side, other in (("classic_lua", "classic_alt"), ("classic_alt", "classic_lua")):
                out = Path(tmp) / side
                pair.prepare(out, src, side)
                self.assertEqual((out / side / "trial_navy.lua").read_text(), "return {}")
                self.assertFalse((out / other / "trial_navy.lua").exists())
                for name in ("army.lua", "sea.lua", "ferry.lua"):
                    self.assertIn(f'require("{side}.trial_navy")'.encode(), (out / side / name).read_bytes())
                    self.assertIn(b'require("lib.navy")', (out / other / name).read_bytes())

    def test_groups_only_checkpoint_retains_original_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "common"
            (src / "lib").mkdir(parents=True)
            data = (pair.AI / "lib/groups.lua").read_bytes()
            (src / "lib/groups.lua").write_bytes(data)
            out = Path(tmp) / "both"
            pair.prepare(out, None, common=src)
            for seat in ("classic_lua", "classic_alt"):
                self.assertEqual((out / seat / "trial_groups.lua").read_bytes(), data.replace(b"\r\n", b"\n"))

    def test_private_siege_list_reaches_purchases_and_groups(self):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "candidate"
            (src / "lib").mkdir(parents=True)
            (src / "lib/tactics.lua").write_bytes(b"return {SIEGE={test=true}}\r\n")
            for seat, other in [("classic_lua", "classic_alt"), ("classic_alt", "classic_lua")]:
                out = Path(tmp) / seat
                pair.prepare(out, src, seat)
                self.assertEqual((out / seat / "trial_tactics.lua").read_bytes(), b"return {SIEGE={test=true}}\n")
                for name in ("main", "army", "purchasing", "siege", "trial_groups"):
                    data = (out / seat / f"{name}.lua").read_bytes()
                    self.assertIn(f'require("{seat}.trial_tactics")'.encode(), data)
                    self.assertNotIn(b'require("lib.tactics")', data)
                self.assertIn(b'require("lib.tactics")', (out / other / "main.lua").read_bytes())
                self.assertFalse((out / other / "trial_tactics.lua").exists())
                self.assertFalse((out / other / "trial_groups.lua").exists())

    def test_tactics_override_keeps_the_groups_from_the_checkpoint(self):
        with tempfile.TemporaryDirectory() as tmp:
            base, selected = Path(tmp) / "base", Path(tmp) / "selected"
            for path, tag in ((base, "old"), (selected, "new")):
                (path / "lib").mkdir(parents=True)
                (path / "lib/tactics.lua").write_text(f'return "{tag}"')
            (base / "lib/groups.lua").write_text('return require("lib.tactics")')
            out = Path(tmp) / "pair"
            pair.prepare(out, selected, common=base)
            for seat, tag in (("classic_lua", "old"), ("classic_alt", "new")):
                self.assertEqual((out / seat / "trial_tactics.lua").read_text(), f'return "{tag}"')
                self.assertEqual((out / seat / "trial_groups.lua").read_text(), f'return require("{seat}.trial_tactics")')
            self.assertEqual(json.loads((out / "sources.json").read_text())["changed"], ["trial_tactics.lua"])

    def test_observation_replay_has_same_groups_on_both_sides(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "pair"
            common = Path(tmp) / "log"
            groups = common / "lib/groups.lua"
            groups.parent.mkdir(parents=True)
            groups.write_text("return {}")
            (common / "army.lua").write_text("return 8")
            pair.prepare(out, None, common=common)
            self.assertEqual(json.loads((out / "sources.json").read_text())["changed"], [])
            for seat in ("classic_lua", "classic_alt"):
                self.assertEqual((out / seat / "trial_groups.lua").read_bytes(), b"return {}")
                self.assertEqual((out / seat / "army.lua").read_bytes(), b"return 8")

    def test_candidate_overrides_only_its_own_baseline_modules(self):
        with tempfile.TemporaryDirectory() as tmp:
            common = Path(tmp) / "original"
            candidate = Path(tmp) / "candidate"
            for folder, number in ((common, 1), (candidate, 2)):
                (folder / "lib").mkdir(parents=True)
                (folder / "lib/groups.lua").write_text(f"return {number}")
            (common / "army.lua").write_text('return require("lib.groups")')
            fingerprint = pair.fingerprint(common)
            out = Path(tmp) / "pair"
            pair.prepare(out, candidate, "classic_lua", common=common)
            for seat, number in (("classic_lua", 2), ("classic_alt", 1)):
                self.assertEqual((out / seat / "trial_groups.lua").read_text(), f"return {number}")
                self.assertEqual((out / seat / "army.lua").read_text(), f'return require("{seat}.trial_groups")')
            self.assertEqual(json.loads((out / "sources.json").read_text())["changed"], ["trial_groups.lua"])
            self.assertEqual(fingerprint, pair.fingerprint(common))
            (common / "lib/groups.lua").write_text("return 0")
            self.assertNotEqual(fingerprint, pair.fingerprint(common))

    def test_wrong_seats_and_unequal_privileges_fail(self):
        fields = dict(difficulty="2", personality="balanced", cheats="none", cheating="0",
                      cost100="100", sees_all="1", fills_garrison="1")
        seats = {"2": dict(fields, engine="classic_lua"), "3": dict(fields, engine="classic_alt")}
        duel.check_seats(seats, "classic_lua,classic_alt")
        with self.assertRaises(ValueError):
            duel.check_seats(seats, "classic_alt,classic_lua")
        seats["3"]["sees_all"] = "0"
        with self.assertRaises(ValueError):
            duel.check_seats(seats, "classic_lua,classic_alt")


if __name__ == "__main__":
    unittest.main()
