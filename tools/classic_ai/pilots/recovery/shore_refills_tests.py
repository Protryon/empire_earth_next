"""Make sure offered replacement work corresponds to real tree orders."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shore_refills as refill
from inland_cutters_tests import command, line


class Refills(unittest.TestCase):
    def test_one_warning_can_hold_a_group(self):
        risk = line(10, "next next.print classic_lua cutters.relief worker=7 shore=312 dest=500")
        control = [line(10, command(7, 312)), line(10, command(9, 312)), line(10, command(8, 500)),
                   line(10, command(4, 312).replace("ok", "no")), line(11, command(6, 312))]
        old = refill.records(control, 2, 20)
        new = refill.records([risk, line(10, command(7, 500)), line(15, command(9, 312))], 2, 20)
        self.assertEqual(refill.first_wave(old, new), (10, 312, {7, 9}))
        self.assertEqual(refill.first_wave(old, old), (None, None, set()))
        for wrong in ([risk, control[1]], [risk.replace("worker=7", "worker=4")],
                      [risk.replace("312", "500")], [risk.replace("10 p2", "11 p2")]):
            with self.subTest(wrong=wrong), self.assertRaises(ValueError):
                refill.first_wave(old, refill.records(wrong, 2, 20))
        with self.assertRaises(ValueError):
            refill.first_wave(new, old)
        with self.assertRaises(ValueError):
            refill.records([control[0].replace("first=7", "first=17")], 2, 20)

    def test_exposure_ends_at_death_or_garrison(self):
        lost = "next next.death unit=citizen id={} d=17 doing=wood killer=1:s07_renaissance_galleon:n"
        log = [line(10, command(2, 312)), line(11, "- deposit unit=3 res=3 amount=15"),
               line(12, lost.format(2)), line(16, lost.format(3) + " x=-10000 y=-10000"),
               line(17, command(8, 312)), line(19, command(8, 312)), line(20, lost.format(6))]
        _, orders = refill.records(log, 2, 20)
        got = refill.window(log, 2, 10, 20, 312, {2, 3, 6}, orders)
        self.assertEqual([got[k] for k in ("dead", "off_map", "naval", "person_ms", "wood")],
                         [1, 1, 1, 18, 15])
        self.assertEqual([got[k] for k in ("shore_orders", "shore_people", "shore_returns")], [3, 2, 1])


if __name__ == "__main__":
    unittest.main()
