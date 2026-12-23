"""Tests for the Classic town force check and matched construction accounting."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_opportunities as s


def log(ms, text, seat=1):
    return f"EE-AI {ms} p{seat} {text} | f=0 w=0 s=0 g=0 i=0"


def seen(ms, n, soldiers, defenses, seat=1):
    return log(ms, f"next next.print classic_lua push.balance n={n} own=200 army={soldiers} towers={defenses}"
                   " citizens=100 seen=30 peak=110 epoch=6 enemy=5 raid=0 threat=0", seat)


def town(ms, buildings, unfinished):
    return f"EE-GAME {ms} p2 sample buildings={buildings} unfinished={unfinished} towers=1"


class Force(unittest.TestCase):
    def test_overlapping_checks_and_equality(self):
        a, b = s.balance([seen(1, 23, 5, 3, 2), seen(2, 20, 95, 5), seen(3, 21, 95, 6), seen(4, 40, 5, 2)], 1, 3)
        self.assertEqual((a["old_workers"], a["without_peak"], a["ratio"]), (1, 1, 200))
        self.assertEqual((b["without_peak"], b["without_towers"], b["ratio"]), (0, 1, 198))

    def test_no_estimate_for_a_small_group(self):
        a, = s.balance([seen(10, 19, -1, -1)], 1, 10)
        self.assertEqual((a["ratio"], a["strong"], a["without_towers"]), (None, 0, 0))
        for row in (seen(10, 20, -1, -1), seen(10, 18, 40, 10)):
            with self.assertRaises(ValueError):
                list(s.balance([row], 1, 10))


class Construction(unittest.TestCase):
    def test_separate_enemies_and_replacement_orders(self):
        orders = "next next.cmd build n=1 a=62 b=7 result=ok"
        loss = "cp building.lost unit=b_hospital built=1 last_owner=1"
        events = [town(1, 5, 2), log(1, loss, 2), log(2, loss, 2), log(3, loss, 1),
                  log(3, "cp building.lost unit=b_hospital built=0 last_owner=1", 2),
                  log(4, orders, 2), log(5, orders, 2), log(6, orders, 1),
                  log(7, "next next.print classic_lua push.column power=120 army=10 strongest=50"),
                  town(8, 6, 1), log(9, loss, 2)]
        data = s.defense(events, 1, 1, 8)
        self.assertEqual((data["lost"], data["hit"], data["starts"], data["same_class"]), (1, 1, 1, 1))
        self.assertEqual((data["first_built"], data["last_built"], data["inferred_additions"]), (3, 5, 3))
        self.assertEqual((data["tested"], data["qualified"]), (1, 1))

    def test_invalid_sample(self):
        with self.assertRaises(ValueError):
            s.sample({"buildings": "3", "unfinished": "5", "towers": "0"})


if __name__ == "__main__":
    unittest.main()
