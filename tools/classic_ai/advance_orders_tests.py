"""Epoch progression through planning, payment, research and cutoff."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from advance_orders import stages


def sample(t, age=3, p=1):
    return f"EE-GAME {t} p{p} sample epoch={age} citizens=60"


def order(t, event, p=1):
    return f"EE-AI {t} p{p} next next.{event} | f=60 w=101 s=12 g=88 i=19"


class AdvanceOrders(unittest.TestCase):
    def test_filters_seats_technology_completions_and_failed_attempts(self):
        lines = [
            sample(1, age=2), sample(10), order(76, "view epoch=3 sol=2 adv=0"),
            order(300009, "view epoch=3 sol=2 adv=0"),
            order(300010, "view epoch=3 sol=1 adv=0"),
            order(300200, "print classic_lua requirements.land epoch=3 type=b_stable"),
            order(320000, "view epoch=3 sol=0 adv=0"),
            order(320001, "print classic_lua epoch.advance from=3 to=4"),
            order(320002, "view epoch=3 sol=0 adv=1"),
            order(320004, "cmd research n=0 a=4 result=refused"),
            order(320005, "cmd research n=1 a=4000 result=ok"),
            order(320009, "cmd research n=1 a=4 result=ok", p=2),
            order(330010, "cmd research n=1 a=4 result=ok"),
            sample(350000, age=4), sample(359000, age=4), sample(360000, age=5, p=2),
            sample(360000, age=4), order(360000, "print classic_lua epoch.advance from=4 to=5"),
        ]
        a, b = stages(lines, 1, 360000)
        self.assertEqual((a["views"], a["late_views"], a["late_missing"], a["last_missing_ms"]),
                         (5, 2, 1, 300010))
        self.assertEqual((a["projects"], a["project_ms"], a["buildings"]), (1, 300200, "b_stable"))
        self.assertEqual((a["requested_ms"], a["paid_ms"], a["payments"], a["reached_sample_ms"]),
                         (320001, 330010, 1, 350000))
        self.assertEqual((b["epoch"], b["views"], b["requests"], b["last_shortfall"]), (4, 0, 0, None))
        self.assertIsNone(b["reached_sample_ms"])

    def test_do_not_fill_missing_stages_or_count_a_gap_after_cutoff(self):
        lines = [sample(10), order(390000, "view epoch=3 sol=2 adv=0"),
                 order(400001, "view epoch=3 sol=0 adv=0"), sample(400000)]
        row, = stages(lines, 1, 400000)
        self.assertEqual(row["last_shortfall"], 2)
        self.assertIsNone(row["requested_ms"])
        self.assertIsNone(row["paid_ms"])

    def test_require_the_exact_observation(self):
        with self.assertRaisesRegex(ValueError, "skipped"):
            list(stages([sample(1), sample(30)], 1, 29))
        with self.assertRaisesRegex(ValueError, "missing"):
            list(stages([sample(1)], 1, 29))


if __name__ == "__main__":
    unittest.main()
