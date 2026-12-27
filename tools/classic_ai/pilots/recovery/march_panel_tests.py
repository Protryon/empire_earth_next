"""The scheduled column report includes unarmed and partially observed groups."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import march_panel as panel


def order(ms, message):
    return f"EE-AI {ms} p1 next next.print classic_lua {message} | f=0 w=0 s=0 g=0 i=0"


class MarchPanel(unittest.TestCase):
    def test_cutoff_respects_both_time_and_seat(self):
        records = [order(12, "test"), order(21, "ignore"), "EE-GAME 20 p2 sample f=5",
                   order(20, "last"), "EE-GAME 20 p1 sample f=0", order(20, "late")]
        self.assertEqual(list(panel.before_sample(records, 1, 20)), [records[0], records[3]])
        with self.assertRaisesRegex(ValueError, "missing cutoff"):
            list(panel.before_sample(records[:4], 1, 20))

    def test_includes_unarmed_and_marks_partial_observation(self):
        rows = [dict(seed="39", seat="1", policy="free", sample_ms="450")]
        records = [order(20, "army.attack id=8 mission=2 size=10"),
                   order(50, "army.march id=8 n=1 at=1 ids=1:inf04_phalanx"),
                   order(201, "army.attack id=9 mission=2 size=30"),
                   order(400, "army.march id=9 n=1 at=1 ids=2:gun_siege04_catapult"),
                   "EE-GAME 450 p1 sample f=0"]
        with TemporaryDirectory() as temp:
            path = Path(temp) / "39/1-free"
            path.mkdir(parents=True)
            (path / "game.log").write_text("\n".join(records))
            a, b = panel.observe(Path(temp), rows, 180)
        self.assertEqual((a["requested"], a["members"], a["wait_ms"], a["guns"], a["full"]), (10, 1, 30, 0, 1))
        self.assertEqual((b["guns"], b["full"], b["observed_ms"], b["barriers"]), (1, 0, 51, 0))

    def test_unknown_class_is_not_zero_guns(self):
        records = [order(1, "army.attack id=4 mission=2 size=10"),
                   order(10, "army.march id=4 n=1 at=1 ids=1:-")]
        with self.assertRaisesRegex(ValueError, "missing class"):
            list(panel.battery.columns(records, 1, 300, {}, armed_only=False))


if __name__ == "__main__":
    unittest.main()
