"""Regression tests for opportunities that do not necessarily change an order."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_decisions as decisions


def event(text, seat=1):
    return f"EE-AI 30 p{seat} next next.print classic_lua {text} | f=0 w=0 s=0 g=0 i=0"


class Decisions(unittest.TestCase):
    def test_real_siege_names_and_kinds(self):
        kinds = {"siege04_ram": 20, "gun_cannon07_culverin_cannon": 10, "gun_artillery08_bombard": 16,
                 "inf02_sampson": 20}
        def read(t, player=1):
            msg = event(f"attack.cover id=5 class={t} at=13,24 target=26", player)
            return list(decisions.receipts([msg], 1, "coverkind", kinds))
        for name in ("inf02_sampson", "siege04_ram", "gun_artillery08_bombard"):
            result = decisions.check({"order_ms": None}, read(name))
            self.assertEqual((result["first_unit"], result["first_site"], result["first_kind"]), (5, 26, name))
        for name in ("gun_cannon07_culverin_cannon", "samson"):
            with self.assertRaises(ValueError):
                read(name)
        with self.assertRaises(ValueError):
            read("siege04_ram", 2)

    def test_deferral_must_match_the_policy(self):
        def read(policy, site, built=1, walking=8):
            msg = event(f"repair.defer worker=3 to=4 class={site} built={built} walking={walking}")
            return list(decisions.receipts([msg], 1, policy, {}))
        self.assertEqual(read("frontstore", "b_guard_tower_bronze")[0]["site"], 4)
        for name in ("frontbuild", "frontstore"):
            self.assertEqual(read(name, "b_dock", 0)[0]["walking"], 8)
            with self.assertRaises(ValueError):
                read(name, "b_dock")
            with self.assertRaises(ValueError):
                read(name, "b_dock", 0, 3)
        with self.assertRaises(ValueError):
            read("frontbuild", "b_guard_tower_bronze")

    def test_no_divergence_before_the_first_opportunity(self):
        r = dict(order_ms=30, opponent_ms=None, tick_ms=32, roll_ms=2)
        items = [dict(unit=10, site=20, time=30, kind="b_capitol")]
        stats = decisions.check(r, items*2)
        self.assertEqual((stats["receipts"], stats["involved"], stats["sites"]), (2, 1, 1))
        for k in ("order_ms", "opponent_ms", "tick_ms"):
            with self.assertRaises(ValueError):
                decisions.check(r | {k: 29}, items)
        with self.assertRaises(ValueError):
            decisions.check(r, [])


if __name__ == "__main__":
    unittest.main()
