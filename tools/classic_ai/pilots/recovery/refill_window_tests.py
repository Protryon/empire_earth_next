"""Separate the first real change to paid orders from unfilled quotes."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refill_window as study


def marker(cls="line", t=5, army=24):
    return (f"EE-AI {t} p2 next next.print classic_lua refill.wait name={cls} "
            f"age=3 field=24 army={army} rate=60 res=iron eta=90 stock=21 goal=111 | f=100")


class RefillTests(unittest.TestCase):
    def setUp(self):
        self.orders = [{(4, 1): 90}, {(4, 1): None}]
        self.before = [dict(ms=3, name="line"), dict(ms=5, name="gun")]
        self.after = [dict(ms=3, name="line"), dict(ms=5, name="rider")]

    def test_use_actual_purchase_in_multi_class_review(self):
        holds = list(study.delays([marker(t=2), marker(), marker("gun"), marker(t=55)], 2, 10))
        self.assertEqual(len(holds), 3)
        h, paid = study.window(self.orders, holds, self.before, self.after)
        self.assertEqual((h["name"], paid), ("gun", [(1, 90), (1, None)]))

    def test_no_producer_means_no_purchase_change(self):
        holds = list(study.delays([marker()], 2, 10))
        self.assertIsNone(study.window(self.orders, holds, self.before, self.before))
        self.assertEqual(list(study.delays([marker()], 1, 10)), [])

    def test_refuse_unrelated_difference(self):
        holds = list(study.delays([marker("gun")], 2, 10))
        for orders in [[{(4, 2): 8}, {(4, 1): 9}], [{(4, 1): 3}, {(4, 1): 9}]]:
            with self.assertRaises(ValueError):
                study.window(orders, holds, self.before, self.after)
        for skipped in [[], holds * 2, list(study.delays([marker()], 2, 10))]:
            with self.assertRaises(ValueError):
                study.window(self.orders, skipped, self.before, self.after)

    def test_riders_have_an_independent_horizon_and_floor(self):
        row = (marker("cav03_horseman", army=5).replace("refill.wait", "refill.rider")
               .replace("field=24", "field=6").replace("eta=90", "eta=600"))
        self.assertEqual(list(study.delays([row], 2, 10)), [])
        self.assertEqual(list(study.delays([row], 2, 10, "rider"))[0]["eta"], 600)
        for bad in [row.replace("600", "601"), row.replace("field=6", "field=5"),
                    row.replace("cav03", "inf03")]:
            with self.assertRaises(ValueError):
                list(study.delays([bad], 2, 10, "rider"))

    def test_shared_support_wait_distinguishes_the_line(self):
        def support(name):
            line = marker(name).replace("refill.wait", "refill.support")
            return list(study.delays([line], 2, 10, "support"))
        self.assertEqual(support("gun_siege04_catapult")[0]["eta"], 90)
        self.assertEqual(support("cav04_bronze_spear_cavalry")[0]["age"], 3)
        with self.assertRaises(ValueError):
            support("inf04_phalanx")

    def test_only_count_complete_ten_minute_windows(self):
        prices = {"gold": {"rider": 60, "line": 0}, "iron": {"rider": 0, "line": 30}, "all": {}}
        with tempfile.TemporaryDirectory() as path:
            d = Path(path)
            (d / "game.log").write_text("")
            names = ["line", "rider", "line"]
            out = study.effects(d, 1, 30, 600030, names, prices)
            self.assertEqual((out["replacement_gold"], out["replacement_iron"], out["exchange"]), (60, 60, 0))
            for start in (None, 31):
                short = study.effects(d, 1, start, 600030, names, prices)
                self.assertEqual(short, dict.fromkeys(out))

    def test_validate_field_before_using_a_hold(self):
        with self.assertRaises(ValueError):
            list(study.delays([marker(army=25)], 2, 10))


if __name__ == "__main__":
    unittest.main()
