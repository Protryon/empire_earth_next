from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import assault_draws as a


def record(t, note):
    return f"EE-AI {t} p2 next next.print classic_lua army.{note} | f=2 w=3 s=4 g=5 i=6"


class Assault(unittest.TestCase):
    a = dict(seed="73", seat="2", order_ms="300", count="1", draws="234", sample_ms="1800", policy="aa")
    b = a | dict(policy="bb")
    lines = [
        record(290, "release id=4 filled=2 cancelled=6"),
        record(400, "march id=4 n=2 at=1 ids=91:gun_siege04_catapult,94:inf04_phalanx"),
        record(400, "roster id=4 lost=0 at=1,2 units=91,94"),
        "EE-AI 490 p2 combat hit source=91 victim=2 owner=1 hp=15",
        "EE-AI 1200 p1 cp unit.death unit=horse id=6 last=94",
        "EE-AI 1299 p2 cp unit.death unit=inf04_phalanx id=94 killer=1:b_guard_tower_bronze:s last=2",
        "EE-AI 1300 p1 cp unit.death unit=horse id=7 last=91",
        "EE-AI 1350 p1 cp unit.death unit=horse id=8 last=75",
    ]
    prices = {"horse": 120, "inf04_phalanx": 60}

    def test_every_pair_has_matching_decision_draws_and_clock(self):
        self.assertEqual(list(a.pairs([self.a, self.b]))[0][0], (73, 2, 300, 1))
        for key, value in (("seat", "1"), ("order_ms", "320"), ("count", "0"), ("draws", "235"),
                           ("sample_ms", "1801"), ("policy", "aa"), ("policy", "../x")):
            with self.assertRaises(ValueError):
                list(a.pairs([self.a, self.b | {key: value}]))
        for bad in ([], [self.a], [self.a, self.b]*2, [r | dict(draws="1/2") for r in [self.a,self.b]]):
            with self.assertRaises(ValueError):
                list(a.pairs(bad))

    def test_order_window_charges_assembly_time(self):
        for from_order, observed, exchange in ((False, 1000, 180), (True, 900, 60)):
            team, row = a.trace(self.lines, 2, 4, 300, 1800, 1, self.prices, from_order=from_order)
            self.assertEqual(set(team), {"91", "94"})
            self.assertEqual((row["release_ms"], row["guns"], row["gun_damage"], row["by_tower"]), (290, 1, 15, 1))
            self.assertEqual((row["observed_ms"], row["exchange"]), (observed, exchange))

    def test_no_missing_duplicate_or_partial_window(self):
        for group, order, end in ((5, 300, 1800), (4, 401, 1800), (4, 300, 1398)):
            with self.assertRaises(ValueError):
                a.trace(self.lines, 2, group, order, end, 1, self.prices)
        with self.assertRaises(ValueError):
            a.trace([self.lines[0], *self.lines], 2, 4, 300, 1800, 1, self.prices)


if __name__ == "__main__":
    unittest.main()
