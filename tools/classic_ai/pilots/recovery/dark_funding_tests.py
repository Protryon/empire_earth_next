"""Complete spending periods while an epoch is requested but unpaid."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dark_funding as funding
import matched_spending_tests as fixtures


def income(ms, amount=10):
    return f"EE-AI {ms} p1 cp income got=40/50/5/{amount}/20 gatherers=4/5/1/1/2 | f=25"


def advance(ms=100):
    return f"EE-AI {ms} p1 next next.print classic_lua epoch.advance from=3 to=4 t=0 | f=20"


def receipt(ms=300, result="ok"):
    return f"EE-AI {ms} p1 next next.cmd research n=1 a=4 b=1 ids=bb first=8 result={result} | f=10"


class DarkSaving(unittest.TestCase):
    def setUp(self):
        self.lines = [*fixtures.Spending.plans, income(56), fixtures.payment(56), advance(),
                      income(120, 600), fixtures.payment(120), advance(130), receipt(150, "failed"),
                      income(210), fixtures.payment(210), receipt(), income(300, 700), fixtures.payment(300)]

    def test_first_intent_and_actual_payment(self):
        self.assertEqual(funding.interval(self.lines, 1, 299), (100, 0))
        self.assertEqual(funding.interval(self.lines, 1, 300), (100, 300))
        self.assertEqual(funding.interval(self.lines, 2, 300), (0, 0))
        with self.assertRaisesRegex(ValueError, "payment"):
            funding.interval([receipt()], 1, 300)
        with self.assertRaisesRegex(ValueError, "payment"):
            funding.interval(self.lines + [receipt(330)], 1, 350)

    def test_boundary_reports_are_excluded(self):
        row = funding.record(self.lines, 1, 399, {})
        self.assertEqual((row["start_ms"], row["through_ms"], row["periods"]), (120, 210, 1))
        self.assertEqual((row["wait_ms"], row["gold"], row["spent_soldiers_iron"]), (200, 10, 15))
        self.assertEqual((row["spent_food"], row["spent_soldiers_food"]), (75, 25))
        self.assertNotIn("periods", funding.record(self.lines, 1, 199, {}))
        self.assertIsNone(funding.record(self.lines, 2, 300, {})["ordered_ms"])

    def test_bows_and_a_missing_gun_have_distinct_receipts(self):
        def purchase(at, tech, name, have, goal, field):
            return [
                f"EE-AI {at} p1 next next.cmd train n=1 a={tech} b=1 first=5 result=ok reason=none",
                f"EE-AI {at} p1 next next.print classic_lua army.refill name={name} tech={tech} "
                f"age=3 have={have} want={goal} army={field} field={field} target=36 cap=360 requested=0",
            ]

        bow, gun = "arch03_simple_bowman", "gun_siege04_catapult"
        names = {"3018": bow, "4028": gun}
        orders = [*purchase(135, 3018, bow, 3, 8, 25), *purchase(165, 4028, gun, 1, 2, 36)]
        row = funding.record(self.lines + orders, 1, 399, names)
        self.assertEqual((row["refill_bows"], row["refill_guns"]), (1, 1))
        with self.assertRaisesRegex(ValueError, "distinct training receipt"):
            funding.record(self.lines + orders + [orders[1]], 1, 399, names)
        with self.assertRaisesRegex(ValueError, "quota"):
            funding.record(self.lines + purchase(155, 3018, bow, 3, 8, 36), 1, 399, names)

    def test_gold_is_last_only_after_a_quote_and_before_payment(self):
        def demand(ms, price):
            return f"EE-AI {ms} p1 next next.print classic_lua demand t1=0/0/0/0/0 t2=3168/0/0/{price}/1650"

        def sample(ms, iron=1650, army=24, seat=1):
            return f"EE-GAME {ms} p{seat} sample epoch=3 army={army} stock=3168/100/100/1100/{iron}"

        logs = [sample(105), demand(110, 1650), sample(120, seat=2), sample(130, iron=1649),
                sample(140, army=23), sample(150), demand(160, 1100), sample(170),
                demand(190, 1650), sample(200)]
        self.assertEqual(funding.missing_gold(logs, 1, 100, 199),
                         dict(reserve_samples=4, only_gold=2, first_missing=140, army24=1))

    def test_periods_must_match(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            funding.record(self.lines + [income(210)], 1, 300, {})
        with self.assertRaisesRegex(ValueError, "mismatched"):
            funding.record([s for s in self.lines if s != income(210)], 1, 300, {})


if __name__ == "__main__":
    unittest.main()
