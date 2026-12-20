"""Reproduce the lead test with minute samples and separate attack controllers."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import conversion


def sample(ms, **changes):
    own = dict(index=3, human=False, value=100, resources={"food": 51}, strength=21, citizens=11)
    other = dict(index=2, human=False, value=100, resources={}, strength=10, citizens=10)
    return dict(game_ms=ms, players=[dict(own, **changes), other, dict(index=1, human=True)])


class ConversionTests(unittest.TestCase):
    def test_require_all_three_leads_and_include_current_stock(self):
        self.assertEqual(conversion.leading(sample(1)), 3)
        for change in (dict(citizens=10), dict(strength=20), dict(value=99)):
            self.assertIsNone(conversion.leading(sample(1, **change)))

    def test_window_requires_eleven_distinct_minute_samples(self):
        data = [sample(m * 60000 + 320) for m in range(110, 121)]
        self.assertEqual(conversion.window([sample(6540001), *data, sample(7200900)], 120), data)
        with self.assertRaises(ValueError):
            conversion.window([*data[:2], sample(6730100), *data[3:]], 120)

    def test_worker_counts_do_not_mix_fishing_boats_or_look_ahead(self):
        def view(at, n):
            return f"debugstring EE-AI {at} p2 next next.view epoch=4 cit={n} idle=0 boats=7 army=1/100 "
        data = conversion.worker_samples([view(1, 4), view(30001, 2), view(60001, 0)], [60000, 95000])
        self.assertEqual(data[60000][2], dict(view_ms=30001, land_workers=2, fishing_boats=7))
        self.assertEqual(data[95000], {})

    def test_look_is_not_a_launch_and_retreat_is_not_a_quick_stop(self):
        def event(ms, msg):
            return f"debugstring EE-AI {ms} p3 next next.print classic_lua army.{msg} | f=0"
        events = [event(1000, "raid sent=2"), event(1001, "push look n=20 ahead"),
                  event(1002, "attack id=8 kind=0 mission=2 target=2 size=32 held=0 slots=8 carriers=0"),
                  event(1003, "attack id=9 kind=0 mission=2 target=2 size=32 held=0 slots=8 carriers=0 navy"),
                  event(1004, "push sent=20 enemy=2 at=10,12"), event(6000, "push done ms=4996 sent=20 back=20 why=nowhere"),
                  event(20000, "push sent=20 enemy=2 at=10,12"), event(25000, "push back why=bled ms=5000"),
                  event(26000, "push done ms=6000 sent=20 back=2 why=home"), event(27000, "raid sent=6"),
                  event(27500, "raid sent=6").replace("p3", "p2"), event(30000, "raid sent=6")]
        self.assertEqual(conversion.activity(events, 3, 1000, 28000),
                         dict(plans=1, raids=1, looks=1, ahead=1, pushes=2, no_targets=1,
                              quick_stops=1, bled=1, repeated_target=1))


if __name__ == "__main__":
    unittest.main()
