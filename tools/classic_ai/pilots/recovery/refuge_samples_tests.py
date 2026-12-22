import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import refuge_samples as samples


def losses(first, size, moved, era, ms):
    for i in range(size):
        yield dict(ms=ms + (60_000 if i + 1 == size else 0), worker=i + first, era=era,
                   before_death=dict(withdrawal="militia") if i < moved else None)


class Samples(unittest.TestCase):
    def score(self, *groups):
        rows = [d for group in groups for d in group]
        epochs = {(d["ms"], d["worker"]): d["era"] for d in rows}
        return samples.worst(reversed(rows), epochs)

    def test_one_minute_is_inclusive_and_starts_at_copper(self):
        row = self.score(losses(1, 10, 10, 1, 100), losses(11, 8, 4, 2, 200_000))
        self.assertEqual(row, dict(losses=8, start_ms=200_000, peak=8, final_militia=4, selected=1))

    def test_a_better_match_later_does_not_replace_a_tied_peak(self):
        row = self.score(losses(1, 9, 4, 2, 100), losses(10, 9, 8, 4, 200_000))
        self.assertEqual(row["start_ms"], 100)
        self.assertEqual(row["selected"], 0)

    def test_below_threshold(self):
        self.assertEqual(self.score(losses(1, 7, 7, 3, 0))["selected"], 0)
        self.assertIsNone(self.score()["start_ms"])

    def test_direction_is_relative_to_raiders(self):
        foes = [(1, 1, 2), (1, 3, 8)]
        self.assertTrue(samples.approach(2, 2, (4, 2), foes))
        self.assertFalse(samples.approach(2, 2, (0, 2), foes))
        self.assertFalse(samples.approach(2, 2, (2, 7), foes))


if __name__ == "__main__":
    unittest.main()
