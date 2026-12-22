"""Check the common save, seat and Lua sources used by window_pairs."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import window_pairs


class WindowPairsTests(unittest.TestCase):
    def setUp(self):
        run = tempfile.TemporaryDirectory()
        self.addCleanup(run.cleanup)
        self.before = Path(run.name, "old", "100")
        self.after = Path(run.name, "new", "100")
        self.stage(self.before, code="v1", end=6000)
        self.stage(self.after)

    def stage(self, folder, *, seed=100, seat=2, start=2000, end=5000, source="foo", at=1999,
              code="v2", opponent="same"):
        (folder / "scripts").mkdir(parents=True, exist_ok=True)
        config = dict(source=source, checkpoint={"at_ms": at}, candidate_seat=seat)
        (folder / "config.json").write_text(json.dumps(config))
        (folder / "positions.csv").write_text(
            f"policy,seed,first_sample_ms,last_sample_ms\ncontrol,{seed},{start},{end}\ncandidate,{seed},{start},{end}\n"
        )
        names = window_pairs.territory_rows.local_bank.duel.ENGINES
        hashes = {names[1] + "/militia.lua": code, names[0] + "/militia.lua": opponent}
        (folder / "scripts/sources.json").write_text(json.dumps({"hashes": hashes}))

    def test_different_run_lengths_share_a_start(self):
        self.assertEqual(window_pairs.check(self.before, self.after, ["militia.lua"]), (100, 2))

    def test_mismatch(self):
        for change in (dict(seed=101), dict(seat=1), dict(start=2100), dict(at=1980), dict(source="bar"),
                       dict(opponent="also changed"), dict(code="v1")):
            with self.subTest(change=change), self.assertRaises(ValueError):
                self.stage(self.after, **change)
                window_pairs.check(self.before, self.after, ["militia.lua"])

    def test_wrong_module_or_same_run(self):
        with self.assertRaises(ValueError):
            window_pairs.check(self.before, self.after, ["civ.lua"])
        with self.assertRaises(ValueError):
            window_pairs.check(self.before, self.before, [])


if __name__ == "__main__":
    unittest.main()
