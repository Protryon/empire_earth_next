"""Check full-game receipts separately from the tactical runner's target samples."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_contacts as c


def record(ms=3200, elapsed=0):
    return [f"EE-AI {ms} p2 - next.cmd move n=1 first=11 a=9 b=6 result=ok",
            f"EE-AI {ms} p2 - next.print classic_lua militia.step worker=11 mine=77 site=8,5 "
            f"from=7,6 to=9,6 elapsed={elapsed} guard=13 at=9,10"]


def example():
    return ["EE-AI 100 p2 next next.cmd gather n=1 first=11 a=77 result=ok",
            "EE-AI 3000 p1 combat hit source=1 victim=11 owner=2 x=7 y=6 hp=30",
            *record(),
            "EE-AI 4300 p1 combat hit source=1 victim=11 owner=2 x=9 y=6 hp=30",
            "EE-AI 4300 p2 next next.death unit=citizen id=11 killer=1:1:sword x=9 y=6",
            "EE-AI 5200 p2 combat hit source=13 victim=1 owner=1 x=20 y=6 hp=31",
            "EE-AI 6100 p2 combat hit source=13 victim=1 owner=1 x=9 y=6 hp=31",
            "EE-AI 8800 p1 combat hit source=1 victim=12 owner=2 x=8 y=5 hp=29",
            "EE-AI 12000 p2 next next.death unit=citizen id=12 killer=1:1:sword x=7 y=5"]


class ContactTests(unittest.TestCase):
    def test_only_tower_supported_steps(self):
        lines = example()[:4] + record(4200, 1000)
        lines[-1] += " cover=tower"
        self.assertEqual(len(c.read(lines, 2, 40000)[-1]), 2)
        self.assertEqual(c.read(lines, 2, 40000, towers=True)[-1], [(4200, 11, 13, 77, (8, 5))])
        with self.assertRaisesRegex(ValueError, "missing accepted"):
            c.read(lines[:2]+lines[3:], 2, 40000, towers=True)

    def test_trigger_and_change_in_victim_are_not_seconds_spent_in_pursuit(self):
        run = c.read(example(), 2, 40000)
        hits, outcome = c.follow(run, run[-1][0], 2)
        self.assertEqual((hits[0][0], outcome["hit_ms"], outcome["further_hits"]), (3000, 3000, 1))
        self.assertEqual((outcome["life_ms"], outcome["guard_contact_ms"], outcome["next_other_ms"]),
                         (1100, 2900, 5600))
        self.assertEqual((outcome["lost"], outcome["nearby_lost"]), (1, 1))
        self.assertEqual(c.first_worker(run, 40000, 2),
                         dict(steps=1, miners=1, incomplete=0, observed=1, lost=1, return_orders=0, guard_contact=1,
                              help_alive=0, help_then_lost=0, other_loss_nearby=1))
        self.assertIsNone(c.follow(c.read(example(), 2, 8000), run[-1][0], 2)[1]["next_other_ms"])

    def test_repeats_and_cutoff(self):
        lines = example()[:4] + record(4300, 1100)
        lines += ["EE-AI 33200 p2 next next.cmd gather n=1 first=11 a=77 result=ok"]
        run = c.read(lines, 2, 33200)
        self.assertEqual(c.first_worker(run, 33200, 2),
                         dict(steps=2, miners=1, incomplete=0, observed=1, lost=0, return_orders=1, guard_contact=0,
                              help_alive=0, help_then_lost=0, other_loss_nearby=0))
        self.assertEqual(c.first_worker(run, 33199, 2)["observed"], 0)
        self.assertEqual(c.first_worker(run, 33199, 2)["incomplete"], 1)
        self.assertEqual(c.read(lines, 1, 33200)[-1], [])

    def test_requires_a_single_accepted_move_with_real_trigger_site_and_guard(self):
        for i, old, new in ((0, "a=77", "a=78"), (1, "victim=11", "victim=10"), (1, "3000", "300"),
                            (2, "n=1", "n=2"), (2, "ok", "failed"), (2, "a=9", "a=7"),
                            (3, "from=7,6", "from=6,6"), (3, "at=9,10", "at=9,15"),
                            (3, "guard=13", "guard=11"), (3, "elapsed=0", "elapsed=1")):
            lines = example()
            lines[i] = lines[i].replace(old, new)
            with self.subTest(line=lines[i]), self.assertRaises(ValueError):
                c.read(lines, 2, 40000)
        with self.assertRaises(ValueError):
            c.read(example()[:4] + record(18200, 15000), 2, 40000)


if __name__ == "__main__":
    unittest.main()
