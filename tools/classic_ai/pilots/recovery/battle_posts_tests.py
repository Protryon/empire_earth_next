"""Verify the distance and duty partitions in replayed defense windows."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battle_posts as posts


def loss(duty="defend", role="pool", ms=120000, distance=17, **fields):
    row = dict(duty=duty, role=role, d=str(distance), ms=ms, first_ms=0, hits=0, new=1, goal="attack")
    row.update(fields)
    return row


class BattlePosts(unittest.TestCase):
    def test_membership_and_activity(self):
        accepted = [(loss(), 60), (loss(ms=120001, distance=25, hits=3, goal="move"), 75),
                    (loss(role="army"), 90), (loss(duty="militia"), 75), (loss(duty="push"), 80),
                    (loss(duty="attack"), 80), (loss(duty="raid"), 90),
                    (loss(duty="retreat"), 100), (loss(duty="none"), 45)]
        cells = posts.summarize(accepted, 120000, 120002, 11)
        self.assertEqual([cells[k] for k in ("linked", "unassigned", "reserve", "guard", "militia",
                                            "offense", "retreat", "other")], [9, 2, 2, 1, 1, 3, 1, 1])
        self.assertEqual([cells[k] for k in ("attacking", "reserve_cost", "reserve_no_hits",
                                            "reserve_new", "reserve_attacking")], [8, 135, 1, 1, 1])
        with self.assertRaises(ValueError):
            posts.summarize(accepted, 120000, 120002, 8)

    def test_only_the_priced_losses_inside_the_window(self):
        excluded = [(loss(ms=119999), 80), (loss(ms=120002), 70), (loss(distance=16), 40),
                    (loss(distance=26), 120), (loss(), 0)]
        self.assertFalse(any(posts.summarize(excluded, 120000, 120002, 0).values()))


if __name__ == "__main__":
    unittest.main()
