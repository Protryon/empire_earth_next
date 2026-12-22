"""A longer game must replay the actual opening and its decisions."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import extension_rows as report


class ExtensionTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.first, self.later = (Path(tmp.name) / name for name in ("first", "later"))
        for root, seconds in ((self.first, 30), (self.later, 60)):
            (root / "scripts").mkdir(parents=True)
            for key in ("ais", "sources"):
                (root / f"scripts/{key}.json").write_text("{}")
            (root / "config.json").write_text(json.dumps(dict(seconds=seconds, seeds=[8])))
            (root / "log").write_text("")
            (root / "report.json").write_text(json.dumps(dict(exit_code=0, outcome="time-cap", game_ms=seconds * 1000)))
            (root / "ticks").write_text("CT 1 ms=30000 rng=1\n" + ("CT 2 ms=60000 rng=2\n" if seconds == 60 else ""))
            lines = ["EE-GAME 0 p0 start seed=8", f"EE-AI 0 p1 cp profile elapsed={seconds}",
                     "EE-AI 150 p1 next next.cmd move a=7 b=8"]
            for t in range(0, seconds + 1, 30):
                for p in (1, 2):
                    lines.append(f"EE-GAME {t*1000} p{p} sample citizens={t+p} boats=1 gather=3/0/1/0/0 army=4 "
                                 f"epoch=2 buildings=4 strength=980 idle=0 got={p if t else 0}/0/0/0/0")
            (root / "game.log").write_text("\n".join(lines) + "\n")

    def test_positions_use_last_sample_and_allow_profiling_differences(self):
        row = report.describe(self.first, self.later, 8, "trial")
        self.assertEqual((row["last_sample_ms"], row["verified_ticks"], row["verified_events"]), (60000, 1, 6))
        self.assertEqual((row["workers"], row["enemy_workers"], row["working"]), (60, 61, 4))
        self.assertEqual((row["gathered"], row["enemy_tail_gathered"]), (2, 4))

    def test_refuse_changed_ticks_decisions_and_inputs(self):
        for name, old, new, message in (("config.json", "[8]", "[9]", "same game"),
                                        ("ticks", "rng=1", "rng=3", "ticks differ"),
                                        ("ticks", "CT 2", "CT 3", "incomplete ticks"),
                                        ("game.log", "move a=7", "move a=8", "event 2"),
                                        ("scripts/sources.json", "{}", "[]", "changed scripts")):
            with self.subTest(name=name):
                path = self.later / name
                contents = path.read_text()
                path.write_text(contents.replace(old, new))
                with self.assertRaisesRegex(ValueError, message):
                    report.check_prefix(self.first, self.later)
                path.write_text(contents)


if __name__ == "__main__":
    unittest.main()
