"""Check accepted training, local volleys and attribution at a paired observation boundary."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bow_windows as report

BOW = "arch05_composite_bow"
PIKE = "inf06_pikeman"


class ArcherWindow(unittest.TestCase):
    def test_measure_orders_within_bounds(self):
        data = report.receipts([(1, BOW, 4, 1, "a"), (2, BOW, 2, 2, "b"),
                                (3, PIKE, 3, 3, "c"), (4, BOW, 1, 4, "d")], 2, 4)
        self.assertEqual((data["bows_paid"], data["pikemen_paid"]), (2, 3))

    def test_identify_without_future_leakage_or_double_counting(self):
        def hit(t, uid, x):
            return t, dict(source=uid, x=str(x), y="2")
        shots = [hit(1, "4", 7), hit(2, "1", 7), hit(2, "1", 7), hit(2, "2", 15),
                 hit(3, "3", 23), hit(4, "4", 8), hit(4, "5", 7)]
        losses = [(False, 2, dict(id="22", unit=PIKE, killer="1:" + BOW + ":s", last="1")),
                  (True, 3, dict(id="2", unit=BOW)), (True, 3, dict(id="4", unit=BOW)),
                  (True, 4, dict(id="5", unit=BOW))]
        args = report.contact(losses, shots, 1, 2, 4, {"3"})
        self.assertEqual((args["bows_hitting"], args["peak_hitting"]), (3, 2))
        self.assertEqual((args["bows_lost"], args["bows_lost_no_window_hit"]), (2, 1))
        self.assertEqual(args["soldiers_killed_by_bows"], 1)

    def test_count_own_spears_in_the_same_window(self):
        events = [(True, 1, dict(id="7", unit=PIKE)), (True, 2, dict(id="9", unit=PIKE)),
                  (True, 2, dict(id="10", unit="inf04_phalanx")), (False, 2, dict(id="11", unit=PIKE)),
                  (True, 3, dict(id="12", unit=PIKE))]
        self.assertEqual(report.contact(events, [], 1, 2, 3)["spears_lost"], 2)

    def test_unobserved_or_hostile_sources(self):
        event = dict(id="8", unit=PIKE, killer="2:" + BOW + ":s", last="7")
        hits = [(2, dict(source="7", x="1", y="2"))]
        data = report.contact([(False, 2, event)], hits, 1, 1, 3)
        self.assertEqual(sum(data.values()), 0)


if __name__ == "__main__":
    unittest.main()
