"""Trace the deadline, list-price stock and purchases before the Bronze request."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bronze_materials as m


def event(time, body, stock="w=165 s=130", seat=1):
    return f"EE-AI {time} p{seat} next next.{body} | f=0 {stock} g=0 i=0"


HOLD = "print classic_lua bronze.university"
PAY = "cmd train n=1 a=3018 b=1 result=ok"
OPEN = "cmd build n=1 a=60 b=21 result=ok"
REQUEST = "print classic_lua epoch.advance from=2 to=3 t=221"


def history(*events):
    return m.history(events, 1, 222000, m.university_id(), {"3018":"arch03_simple_bowman"})


class BronzeTests(unittest.TestCase):
    def test_measure_only_accepted_payments_inside_window(self):
        row = history(event(10, PAY), event(100, HOLD), event(200, OPEN, seat=2),
                      event(300, OPEN.replace("ok", "refused")), event(401, PAY, "w=20 s=50"),
                      event(180100, PAY, "w=180 s=43"), event(186000, "print seen", "w=175 s=50"),
                      event(187034, OPEN), event(190000, PAY.replace("n=1", "n=2")), event(221000, REQUEST),
                      event(221001, PAY))
        self.assertEqual(row["reserve_ms"], 100)
        self.assertEqual(row["first_bow_ms"], 401)
        self.assertEqual(row["bowmen"], 4)
        self.assertEqual(row["early_max_wood"], 165)
        self.assertEqual(row["first_full_list_price_ms"], 186000)
        self.assertEqual(row["delay_ms"], 186934)
        self.assertEqual(row["requested_ms"], 221000)

    def test_do_not_assume_the_university_qualified_the_player(self):
        row = history(event(100, HOLD), event(200, REQUEST), event(300, OPEN))
        self.assertIsNone(row["delay_ms"])
        self.assertEqual(row["requested_ms"], 200)
        self.assertEqual(row["bowmen"], 0)

    def test_missing_and_duplicate_hold(self):
        row = history(event(100, PAY), event(200, REQUEST))
        self.assertIsNone(row["reserve_ms"])
        self.assertIsNone(row["bowmen"])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            history(event(1, HOLD), event(2, HOLD))

    def test_mismatched_panels(self):
        row = dict(seed="19", seat="2", offset="1", policy="home", order_ms="", sample_ms="150000")
        with self.assertRaisesRegex(ValueError, "unmatched"):
            list(m.compare([], [row, row | dict(policy="bookFive", offset="5")]))


if __name__ == "__main__":
    unittest.main()
