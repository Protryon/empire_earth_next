import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shelter_losses as flight


class ShelterLosses(unittest.TestCase):
    def setUp(self):
        self.probe = {10: dict(kind="drop", dot="-5", land="1", threat="-1", recent="1", at="4,4", to="40,20")}
        self.move = dict(ms=10, workers=[17, 29])
        self.loss = dict(ms=5400, worker=17, before_contact=dict(evacuation=0, ms=10), before_death=None,
                         contact_ms=5010, x=5, y=7, now="move")
        self.report = dict(evacuations=[self.move], casualties=[self.loss])

    def test_only_deaths_without_a_load_in_the_window(self):
        for paid, start, end in [({17}, 0, 5400), (set(), 0, 5399), (set(), 5401, 7000)]:
            self.assertFalse(any(flight.summarize(self.report, self.probe, paid, start, end).values()))
        a = flight.summarize(self.report, self.probe, set(), 5400, 6000)
        self.assertEqual({k for k, v in a.items() if v}, {"combat_without_delivery", "before_contact", "drop",
                          "moving", "recent", "toward_or_sideways", "hit_within_5s", "died_near_hit"})
        self.loss.update(before_contact=None, before_death=dict(withdrawal="militia"))
        b = flight.summarize(self.report, self.probe, set(), 0, 5400)
        self.assertEqual((b["before_contact"], b["last_militia"]), (0, 1))

    def test_contact_must_follow_the_order_to_that_worker(self):
        for change in (dict(worker=18), dict(contact_ms=10), dict(before_contact=dict(evacuation=0, ms=9))):
            report = self.report | dict(casualties=[self.loss | change])
            with self.assertRaisesRegex(ValueError, "invalid shelter"):
                flight.summarize(report, self.probe, set(), 0, 5400)

    def test_estimate_stops_at_three_tiles_or_the_goal(self):
        enemies = [(5, 0, 2), (0, 0, 2), (3, 1, 2)]
        self.assertEqual(flight.forecast((0, 0), (0, 0), enemies), (1, 1))
        self.assertEqual(flight.forecast((0, 0), (1, 0), enemies), (1, 1))
        self.assertEqual(flight.forecast((0, 0), (15, 0), enemies), (1, 2))
        self.assertEqual(flight.forecast((0, 0), (-5, 0), enemies), (1, 0))


if __name__ == "__main__":
    unittest.main()
