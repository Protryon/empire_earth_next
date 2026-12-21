"""Check Classic's worker losses, replacement orders and follow-up windows."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from recovery import citizen_orders, summary


def sample(ms, land, boats=0, food=1, wood=0):
    return ms, dict(citizens=str(land + boats), boats=str(boats), army="3", got=f"{food}/{wood}/0/0/0")


def death(ms, seat=1):
    return dict(ms=ms, player=seat, now="move", band="0_12", killer_class="raider")


class RecoveryTests(unittest.TestCase):
    def test_gathering_includes_boats_and_checks_the_cutoff_even_without_deaths(self):
        def row(ms, epoch, workers, boats, gathering):
            _, fields = sample(ms, workers, boats)
            return ms, dict(fields, epoch=str(epoch), gather=gathering, idle="1")

        rows = [row(0, 1, 20, 0, "0/0/0/0/0"),
                row(30_000, 2, 18, 2, "1/0/0/0/1"),
                row(60_000, 2, 17, 2, "1/0/0/0/1"),
                row(90_000, 3, 0, 0, "0/0/0/0/0"),
                row(120_000, 3, 20, 0, "0/0/0/0/0")]
        self.assertNotIn("low_gathering", summary(rows, [], 1, []))
        report = summary(rows, [], 1, [], through_ms=90_000, low_gathering=10)
        self.assertEqual(report["low_gathering"], [
            dict(ms=30_000, land=18, boats=2, gathering=2, idle=1, army=3)])
        zero = summary(rows, [], 1, [], low_gathering=0)
        self.assertEqual([r["ms"] for r in zero["low_gathering"]], [120_000])
        with self.assertRaises(ValueError):
            summary(rows, [], 1, [], low_gathering=101)

    def test_accepted_citizens_use_queue_increase_and_preserve_same_tick_orders(self):
        lines = [
            "EE-AI 11 p1 next next.cmd train n=2 a=1074 b=5 result=ok reason=none | f=42",
            "EE-AI 11 p1 next next.cmd train n=1 a=1074 b=1 result=ok",
            "EE-AI 12 p1 next next.cmd train n=0 a=1074 b=1 result=refused",
            "EE-AI 13 p2 next next.cmd train n=1 a=1074 b=1 result=ok",
            "EE-AI 14 p1 next next.cmd train n=1 a=2024 b=1 result=ok",
            "EE-AI 15 p1 next next.cmd research n=1 a=1074 b=1 result=ok",
        ]
        self.assertEqual(list(citizen_orders(lines, 1, 1074)), [(11, 2), (11, 1)])
        self.assertEqual(list(citizen_orders(lines, 1, 2024)), [(14, 1)])

    def test_earliest_tied_peak_and_strict_pre_damage_reference(self):
        rows = [sample(0, 20, 3), sample(10, 19, 8), sample(30, 18, 8), sample(60_000, 20),
                sample(120_000, 17), sample(300_017, 22), sample(330_017, 21)]
        deaths = [death(t) for t in [60_030, 60_010, 30, 10]] + [death(20, 2)]
        orders = [(9, 1), (10, 2), (35, 4), (300_017, 1), (300_018, 2)]
        result = summary(rows, deaths, 1, orders)
        self.assertEqual(result["peak"], dict(first_ms=10, last_ms=30, total=2, moving=2))
        self.assertEqual(result["recovery"], dict(
            before_ms=0, land_before=20, after_ms=30, land_after=18, restored_ms=60_000,
            observed_after_ms=329_987, five_minute_ms=300_017, land_at_five_minutes=22,
            orders_through_ms=300_017, first_order_ms=10, citizens_ordered=7,
        ))

    def test_matched_cutoff_excludes_future_kills_orders_and_recovery(self):
        rows = [sample(0, 40), sample(30_000, 38, 5), sample(60_000, 45), sample(400_000, 50)]
        result = summary(rows, [death(24_000), death(34_000), death(35_000)], 1, [(32_000, 3)], 37_000)
        self.assertEqual((result["through_ms"], result["land_left"], result["peak"]["total"]), (30_000, 38, 1))
        recovery = result["recovery"]
        self.assertEqual(recovery["observed_after_ms"], 6_000)
        self.assertEqual((recovery["citizens_ordered"], recovery["orders_through_ms"]), (0, 30_000))
        for key in ("first_order_ms", "restored_ms", "five_minute_ms", "land_at_five_minutes"):
            self.assertIsNone(recovery[key])

    def test_tail_uses_income_after_nearest_boundary_and_excludes_boats(self):
        rows = [sample(0, 2), sample(30_017, 4, food=99), sample(60_017, 5, food=3),
                sample(330_000, 6, 5, food=2, wood=7)]
        result = summary(rows, [], 1, [])
        self.assertEqual((result["tail_ms"], result["tail_gathered"]), (299_983, 12))
        self.assertEqual((result["land_left"], result["army_left"]), (6, 3))
        self.assertNotIn("recovery", result)

    def test_missing_pre_attack_sample(self):
        result = summary([sample(10, 3)], [death(10)], 1, [])
        self.assertEqual(result["peak"]["total"], 1)
        self.assertNotIn("recovery", result)
        self.assertIsNone(result["tail_gathered"])

    def test_requires_an_ordered_sample_in_the_window(self):
        with self.assertRaisesRegex(ValueError, "no samples"):
            summary([sample(100, 10)], [], 1, [], 90)
        with self.assertRaisesRegex(ValueError, "increasing"):
            summary([sample(100, 10), sample(100, 9)], [], 1, [])


if __name__ == "__main__":
    unittest.main()
