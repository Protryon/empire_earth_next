"""Classify a death on a report boundary using only earlier food measurements."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_loss_places as places


def samples():
    # The first ten minutes finish at t=605000, between economic reports.
    return [dict(ms=i*30000, workers=10, rich=i > 0) for i in range(22)]


def death(t, band=0, own=0, tower=5):
    return t, "74", places.food.LOG.DISTANCE_BANDS[band], own, tower, "gold", "move", "soldier"


class PlaceTests(unittest.TestCase):
    def test_clocks_and_exposure(self):
        events = [death(4999), death(5000), death(30000), death(30001, 1, 2), death(605000, 2, 0, -1),
                  death(630000, 3, 1)]
        c = places.split(samples(), events, 5000, 630000)
        self.assertEqual(c["early", False]["dead"], 2)
        self.assertEqual(c["early", False]["uncovered_tower"], 2)
        self.assertEqual(c["early", False]["citizen_ms"], 250000)
        self.assertEqual(c["early", True]["edge"], 1)
        self.assertEqual(c["early", True]["citizen_ms"], 5750000)
        self.assertEqual(c["early", True]["uncovered"], 0)
        tail = c["later", True]
        self.assertEqual((tail["dead"], tail["mining"], tail["unknown"]), (2, 2, 1))
        self.assertEqual((tail["far"], tail["uncovered_moving"], tail["uncovered_no_tower"]), (1, 1, 1))
        self.assertEqual(tail["citizen_ms"], 250000)

    def test_bad_clock_or_death_after_cutoff(self):
        for series, start, stop, deaths in (
            (samples(), 10, 609000, []), (samples(), 630000, 630000, []),
            (samples()[::3], 5, 630000, []), (samples(), 5, 630000, [death(630001)]),
            (samples(), 0, 630000, [death(0)]),
        ):
            with self.assertRaises(ValueError):
                places.split(series, deaths, start, stop)


if __name__ == "__main__":
    unittest.main()
