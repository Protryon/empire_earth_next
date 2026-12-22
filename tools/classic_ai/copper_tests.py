"""Offline tests of the Copper checkpoint and scoring contracts."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper


class CopperTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.src = Path(tmp.name)
        self.out = self.src / "load"
        self.out.mkdir()

    def test_replay_checks_entire_tail(self):
        (self.src / "ticks").write_text("CT 1 ms=100\nCT 2 ms=200 rng=a\nCT 3 ms=300 rng=b\n")
        ticks = self.out / "ticks"
        ticks.write_text("LOADED ms=100 pt=1\nCT 1 ms=200 rng=a\nCT 2 ms=300 rng=b\n")
        self.assertEqual(copper.compare(self.src, self.out), 2)
        ticks.write_text("CT 1 ms=200 rng=a\nCT 2 ms=300 rng=c\n")
        self.assertEqual(copper.compare(self.src, self.out, allow_drift=True), dict(equal_ticks=1, fields=["rng"]))
        for end in ["", "CT 2 ms=300 rng=c\n", "CT 3 ms=300 rng=b\n"]:
            ticks.write_text("CT 1 ms=200 rng=a\n" + end)
            with self.assertRaises(ValueError):
                copper.compare(self.src, self.out)

    def test_script_and_memory_match_each_seat(self):
        (self.out / "ticks").write_text("LOADED ms=100 pt=1\n")
        saved, loaded = "", ""
        for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
            state = f"bytes=40 memory=25 hash=abc{seat}"
            saved += f"EE-AI 100 p{seat} next next.save {state} |\n"
            loaded += f"EE-AI 0 p{seat} next next.load {state} script={engine}.main |\n"
        (self.src / "trace").write_text(saved)
        trace = self.out / "trace"
        trace.write_text(loaded)
        copper.check_load(self.src, self.out, 100)
        for bad in [loaded.replace("abc2", "abc3"), loaded.replace("classic_alt", "classic_lua"), ""]:
            trace.write_text(bad)
            with self.assertRaises(ValueError):
                copper.check_load(self.src, self.out, 100)

    def test_repeat_must_match_the_loaded_tail(self):
        from types import SimpleNamespace
        from unittest.mock import patch
        args = SimpleNamespace(root=self.src, seconds=60)
        original = self.src / "16"
        original.mkdir()
        (original / "ticks").write_text("CT 1 ms=200 rng=a\n")
        (self.out / "ticks").write_text("CT 1 ms=200 rng=b\n")
        repeat = self.src / "repeat" / "16"
        repeat.mkdir(parents=True)
        row = dict(seed=16, copper_ms=100, sha256="saved")
        report = dict(outcome="time-cap", game_ms=200)
        with patch.object(copper, "check_load"), patch.object(copper, "measures"):
            def assess():
                return copper.assess(args, row, None, self.out, report, lambda *a: None)
            (repeat / "ticks").write_text("CT 1 ms=200 rng=c\n")
            with self.assertRaisesRegex(ValueError, "non-deterministic"):
                assess()
            (repeat / "ticks").write_text("CT 1 ms=200 rng=b\n")
            result = assess()
            self.assertEqual(result["uninterrupted_drift"], dict(equal_ticks=0, fields=["rng"]))
            self.assertEqual(result["verified_ticks"], 1)

    def test_swapped_modules(self):
        alt = self.src / "candidate"
        alt.mkdir()
        (alt / "main.lua").write_text("return require('classic_lua.foo')\n")
        for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
            folder = self.out / str(seat)
            copper.pair.prepare(folder, alt, engine)
            self.assertEqual((folder / engine / "main.lua").read_text(), f"return require('{engine}.foo')\n")
            self.assertNotIn(b".foo'", (folder / copper.duel.ENGINES[3-seat] / "main.lua").read_bytes())

    def test_cap_and_unreached_bronze(self):
        player = dict(citizens=40, value=300, resources={"food": 100}, army=8, strength=500, towers=2)
        report = dict(outcome="time-cap", players=[dict(player, index=i) for i in copper.SEATS],
                      epoch_ms={"2": [1, 1, 1, 60001], "3": [1, 1, 30000]})
        trace = self.out / "trace"
        trace.write_text("debugstring EE-AI 12 p3 cp losses citizens=2 buildings=1 other=0\n")
        players = copper.measures(report, trace, 1)
        self.assertEqual(players[2]["to_bronze_ms"], 60000)
        self.assertIsNone(players[3]["to_bronze_ms"])
        stats = copper.summarize([dict(seed=16, candidate=3, players=players)])
        self.assertEqual(stats["reached"], [0, 1])
        self.assertEqual(stats["outcomes"]["cap"], 1)
        self.assertIsNone(stats["median_bronze_gap_minutes"])
        self.assertEqual(stats["mean_gap"]["lost_citizens"], 2)


if __name__ == "__main__":
    unittest.main()
