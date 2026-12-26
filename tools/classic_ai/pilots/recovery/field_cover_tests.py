"""Verify that a field-defense comparison stays at the first changed granary."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import field_cover as f


class Cover(unittest.TestCase):
    proposal = ("EE-AI 150 p1 next next.print classic_lua tower.fields granary=9 at=22,18 "
                "workers=5 covered=4 site=19,18")
    pay = "EE-AI 150 p1 next next.cmd build n=1 a=461 b=32 result=ok"
    start = "EE-AI 150 p1 next next.print classic_lua build.start b_guard_tower_copper"
    lines = [proposal, pay, start]

    def test_require_paid_tower_on_the_affected_step(self):
        self.assertEqual(f.tower_order(self.lines, 1, 150)["tower"], "32")
        for invalid in (self.lines[:2], self.lines[1:], self.lines[::-1], self.lines * 2,
                        [self.proposal, self.pay.replace("ok", "refused"), self.start],
                        [self.proposal, self.pay.replace("p1", "p2"), self.start],
                        [self.proposal.replace("covered=4", "covered=6"), self.pay, self.start]):
            with self.assertRaises(ValueError):
                f.tower_order(invalid, 1, 150)

    def test_additional_builders_must_match_a_single_accepted_order(self):
        paid = self.pay.replace("n=1", "n=2 first=7")
        crew = "EE-AI 150 p1 next next.print classic_lua tower.crew id=32 n=2 builders=7,8"
        lines = [self.proposal, paid, crew, self.start]
        self.assertEqual(f.tower_order(lines, 1, 150)["builders"], 2)
        for bad in ("", crew.replace("7,8", "7,7"), crew.replace("7,8", "8,7"), crew.replace("32", "23"),
                    crew.replace("n=2", "n=3"), crew.replace("p1", "p2")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                f.tower_order([self.proposal, paid, bad, self.start], 1, 150)
        with self.assertRaisesRegex(ValueError, "oversized"):
            f.tower_order([self.proposal.replace("workers=5", "workers=4"), *lines[1:]], 1, 150)

    def test_horizon_distance_and_owner_and_unique_citizen_ids(self):
        death = "EE-AI 220 p1 next next.death unit=citizen id=123 x=16 y=18 killer=2:pike:s"
        entries = self.lines + [
            "EE-AI 150 p1 - deposit res=2 store=9 amount=15",
            "EE-AI 150 p1 - deposit res=2 store=4 amount=10",
            "EE-AI 155 p1 - deposit res=3 store=9 amount=30",
            "EE-AI 160 p2 combat hit source=41 victim=9 owner=1 x=28 y=18 hp=45",
            "EE-AI 162 p2 combat hit source=41 victim=7 owner=1 x=28 y=19 hp=45",
            "EE-AI 165 p1 combat hit source=32 victim=41 owner=2 x=23 y=21 hp=20",
            "EE-AI 170 p1 combat hit source=31 victim=41 owner=2 x=23 y=21 hp=10",
            "EE-AI 190 p1 cp building.lost unit=b_farm id=3 built=0 x=22 y=16 last_owner=2",
            "EE-AI 206 p1 cp building.lost unit=b_farm id=5 built=1 x=22 y=20 last_owner=2",
            death, death, death.replace("123", "122").replace("x=16", "x=14"),
            death.replace("123", "121").replace("2:pike", "-1:-"),
            "EE-AI 260 p1 cp building.lost unit=b_granary id=9 built=1 x=22 y=18 last_owner=2",
            "EE-AI 270 p1 - deposit res=2 store=9 amount=10"]
        args = dict(granary="9", center="22,18", tower="32")
        actual = f.measure(entries, 1, 150, 260, **args)
        self.assertEqual(actual, dict(food=15, incoming_hits=1, citizens=1, fields_lost=1,
                                      granary_lost_ms=None, original_tower_hits=1))
        self.assertEqual(f.measure(entries, 1, 150, 270, **args)["granary_lost_ms"], 260)
        with self.assertRaises(ValueError):
            f.measure(entries, 1, 150, 271, **args)

    def test_measure_the_identical_store_at_the_shared_end(self):
        base = dict(seed="112", seat="1", order_ms="150", count="0", draws="", sample_ms="502",
                    end_ms="601", policy="home")
        trial = base | dict(policy="fieldClose", end_ms="517")
        with patch.object(f.assault_draws, "draw_lines", side_effect=[
                ["EE-AI 501 p1 - deposit res=2 store=9 amount=15",
                 "EE-AI 502 p1 - deposit res=2 store=9 amount=15"], self.lines]):
            row, = f.compare([], [base, trial], [300])
        self.assertEqual((row["observed_ms"], row["base_food"], row["trial_food"]), (352, 15, 0))

    def test_reject_invalid_or_unshared_stop(self):
        game = dict(sample_ms="500", end_ms="501")
        self.assertEqual(f.shared_end([game, game], 100), 500)
        for changed in ({"sample_ms": "400"}, {"end_ms": "499"}):
            with self.assertRaisesRegex(ValueError, "shared end"):
                f.shared_end([game, game | changed], 100)
        with self.assertRaisesRegex(ValueError, "shared end"):
            f.shared_end([game, game], 500)


if __name__ == "__main__":
    unittest.main()
