"""Check distance, dispatch windows and credited loads in Classic mine replays."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pilots.recovery import outposts


def order(ms, worker, patch=50):
    return f"EE-AI {ms} p2 next next.cmd gather n=1 first={worker} a={patch} result=ok"


def note(ms, body):
    return f"EE-AI {ms} p2 next next.print classic_lua {body}"


def trace():
    # Both mines are 24 tiles east. Only the one one tile north is distant.
    return [
        note(100, "militia.zone at=34,21 source=militia flee=8"),
        note(40100, "supply.mines kind=iron limit=2 from=10,10 want=6 assigned=3 "
                    "sites=50:34,11:3:full/51:34,10:4:full"),
        order(40100, 6), order(40100, 5), order(40200, 6),
        order(40300, 2).replace("ok", "refused"),
        order(40400, 3), order(40500, 3, 51),
        "EE-AI 40501 p1 - deposit unit=3 res=6 amount=20",
        "EE-AI 40600 p2 - deposit unit=6 res=5 amount=10",
        "EE-AI 40700 p2 - deposit unit=3 res=6 amount=15",
        "EE-AI 40800 p2 next next.death unit=citizen id=5 killer=1:unit:archer",
        "EE-AI 340100 p2 - deposit unit=6 res=6 amount=15",
        "EE-AI 340101 p2 - deposit unit=6 res=6 amount=13",
    ]


class OutpostTests(unittest.TestCase):
    def test_latest_warning_takes_precedence(self):
        self.assertIsNone(outposts.expired([100, 31000], 40100))
        self.assertIsNone(outposts.expired([100], 30100))
        self.assertEqual(outposts.expired([100, 120101], 120100), 100)
        self.assertIsNone(outposts.expired([100], 120101))

    def test_repeat_orders_receipt_order_and_reassignment(self):
        r = outposts.observe(trace(), 2, 650000)
        self.assertEqual((r["observations"], r["over"], r["over_recent"]), (1, 1, 1))
        self.assertEqual((r["windows"], r["first"], r["later"]), (1, 2, 1))
        self.assertEqual((r["first_5m_matching"], r["first_5m_metal"], r["first_5m_deaths"]), (1, 15, 1))
        self.assertEqual((r["first_10m_matching"], r["first_10m_metal"]), (1, 28))
        self.assertEqual((r["later_5m_any"], r["later_5m_metal"]), (1, 15))

    def test_incomplete_followup_is_not_zero_income(self):
        r = outposts.observe(trace(), 2, 340100)
        self.assertEqual((r["first_5m_observed"], r["later_5m_observed"], r["first_10m_observed"]), (2, 0, 0))
        self.assertEqual(r["later_5m_any"], 0)
        self.assertEqual(outposts.observe([trace()[0].replace("34,21", "34,22"), *trace()[1:]], 2, 650000)["windows"], 0)

    def test_incompatible_traces(self):
        mutations = [
            ("individual", [order(50000, 8).replace("n=1", "n=2")]),
            ("origin", [trace()[1].replace("10,10", "11,10")]),
        ]
        for message, extra in mutations:
            with self.assertRaisesRegex(ValueError, message):
                outposts.observe(trace() + extra, 2, 650000)
        with self.assertRaisesRegex(ValueError, "mine and delivery"):
            outposts.observe(trace()[:6], 2, 650000)
        with self.assertRaisesRegex(ValueError, "duel or cutoff"):
            outposts.observe(trace(), 2, 650000, seed=7)


if __name__ == "__main__":
    unittest.main()
