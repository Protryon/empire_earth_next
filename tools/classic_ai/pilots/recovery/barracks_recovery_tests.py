"""Separate queue, payment, budget check, and population at the final sample."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import barracks_recovery as b


def trace():
    return [(15, "building.lost", "unit=b_barracks built=1"),
            (17, "next.print", "classic_lua build.queue b_barracks e=0"),
            (21, "next.print", "classic_lua build.start b_barracks"),
            (33, "next.cmd", "train n=1 a=2024 b=1 result=failed"),
            (45, "next.cmd", "train n=1 a=2024 b=1 result=ok"),
            (48, "next.print", "classic_lua epoch.advance from=2 to=3 t=40"),
            (50, "next.print", "classic_lua defense.copper army=0"),
            (61, "next.cmd", "train n=1 a=1074 b=1 result=ok"),
            (900_021, "next.cmd", "train n=1 a=2024 b=1 result=ok")]


class Rebuild(unittest.TestCase):
    def test_paid_spears_only_in_half_open_period(self):
        row = b.sequence(trace(), 21)
        self.assertEqual(row, dict(loss_ms=15, queue_ms=17, build_ms=21, first_spear_ms=45,
                                   spears_15m=1, saving_ms=48, probe_ms=50,
                                   first_spear_after_saving_ms=900_021))
        self.assertIsNone(b.sequence(trace()[:-1], 21)["first_spear_after_saving_ms"])
        self.assertIsNone(b.sequence(trace()[:2], 21)["first_spear_ms"])

    def test_ignore_foundations_and_reject_another_operational_trainer(self):
        for events in (trace()[1:], [(15, "building.lost", "unit=b_barracks built=0")] + trace()[1:],
                       trace()[:2]+trace()[3:]):
            with self.assertRaisesRegex(ValueError, "barracks"):
                b.sequence(events, 21)

    def test_end_counts_stay_separate_from_matched_samples(self):
        def read(path, citizen_losses):
            citizen_losses.extend([dict(player=2, ms=21, now="move"),
                                   dict(player=2, ms=60_021, now="wood"), dict(player=1, ms=99, now="wood")])
            last = (1_800_017, dict(citizens="115", boats="1", army="8"))
            return {}, {}, {2: [last]}, {2: {3:1_235_000}}
        r = dict(seat=2, order_ms=21, sample_ms=1_000_000, end_ms=1_830_350, land_combat_deaths=2)
        with (patch.object(b.log, "read", read), patch.object(b.metal_crews, "events", return_value=trace())):
            x = b.evaluate("example", r)
            self.assertEqual([x[k] for k in ("last_workers", "last_army", "dead_60s", "moving_60s",
                                             "cutting_60s", "dead_15m")], [114, 8, 1, 1, 0, 2])
            with self.assertRaisesRegex(ValueError, "history"):
                b.evaluate("example", r | dict(land_combat_deaths=3))
            with self.assertRaisesRegex(ValueError, "final sample"):
                b.evaluate("example", r | dict(end_ms=1_900_000))

    def test_require_distinct_draws(self):
        row = dict(seed=101, seat=2, count=2, order_ms=21, policy="home", sample_ms=50, end_ms=100, result="cap")
        with patch.object(b, "evaluate", return_value={}) as mocked:
            with self.assertRaisesRegex(ValueError, "repeated"):
                list(b.panel([row, row], (Path("p1"), Path("p2"))))
            mocked.assert_called_once_with(Path("p2/rnghomeAt21R200/101/game.log"), row)


if __name__ == "__main__":
    unittest.main()
