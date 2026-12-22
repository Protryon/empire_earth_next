import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import army_roster


def roster(t, stale=2, idle=1):
    return (f"EE-AI {t} p2 next next.print classic_lua army.roster listed=10 stale={stale} "
            f"duplicate=0 moved=0 held=11 missing=1 idle={idle} first=222 | f=400 w=400")


class ArmyRosterTests(unittest.TestCase):
    def test_snapshots_exclude_orders_and_out_of_window_records(self):
        lines = [roster(10), roster(11).replace(" p2 ", " p1 "),
                 "EE-AI 12 p2 next next.print classic_lua army.roster task=push at=5,4 units=2,3,4",
                 roster(20, stale=4, idle=0), roster(30)]
        data = army_roster.summary(army_roster.snapshots(lines, 2, 20))
        self.assertEqual((data["samples"], data["stale_sum"], data["stale_max"]), (2, 6, 4))
        self.assertEqual((data["idle_sum"], data["idle_last"]), (1, 0))

    def test_bad_samples(self):
        for data in ([], [roster(0, idle=2)], [roster(0, stale=11)], [roster(20), roster(10)]):
            with self.subTest(lines=data), self.assertRaises(ValueError):
                army_roster.snapshots(data, 2, 30)


if __name__ == "__main__":
    unittest.main()
