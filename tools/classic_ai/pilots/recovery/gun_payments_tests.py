"""Pay for accepted quantities and link known riders to combat without assuming all orders arrived."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_payments as report
from artillery_windows_tests import GUN, line

RIDER = "cav07_royal_cuirassier_sword"
MUSKET = "inf08_musketeer"


class Orders(unittest.TestCase):
    def test_window_only_own_samples(self):
        lines = ["EE-GAME 4 p2 sample epoch=6", "EE-GAME 5 p1 sample epoch=5", "EE-GAME 6 p1 sample epoch=7",
                 "EE-GAME 7 p2 sample epoch=9", "EE-GAME 8 p1 sample epoch=9"]
        self.assertEqual(report.window(lines, 1, 9), (6, 8))
        self.assertEqual(report.window(lines, 1, 6), (None, 6))
        self.assertEqual(report.window(lines, 1, 7), (6, 7))

    def test_alerts_apply_on_the_same_step(self):
        events = [(ms, report.DECISION + d) for ms, d in (
            (5, "dispatch.defend why=hit"), (6, "gun.hold for=x"), (6, "gun.hold for=y"),
            (7, "army.counter id=41"), (7, "counter.riders name=unit seen=12 goal=6 order=2"),
            (8, "dispatch.clear"), (11, "dispatch.defend why=incursion"))]
        orders = [(ms, name, n, 1, "abc") for ms, name, n in (
            (4, GUN, 1), (5, GUN, 2), (6, MUSKET, 3), (7, "inf08_halberdier", 1),
            (8, GUN, 1), (9, RIDER, 3), (10, MUSKET, 6), (12, GUN, 1))]
        paid = report.receipts(orders, report.decisions(events), 6, 10)
        self.assertEqual((paid["guns_paid"], paid["guns_defending"], paid["siege"]), (5, 3, 1))
        self.assertEqual((paid["gun_holds_sampled"], paid["counter_requested"]), (1, 2))
        self.assertEqual((paid["line"], paid["old"], paid["poles"], paid["cuirassiers"]), (3, 1, 1, 3))

    def test_spatial_cluster_counts_each_source_once(self):
        hits = [(0, "4", 10, 10), (10, "4", 10, 10), (20010, "3", 10, 18),
                (20011, "2", 18, 10), (20012, "1", 32, 12)]
        self.assertEqual(report.together(hits), 2)
        self.assertEqual(report.together([]), 0)

    def test_parties_join_chunks_without_filling_missing_ids(self):
        party = report.DECISION + "party.sent id=12 n=3 phase=6 members="
        lines = [line(4, party+"1,2"), line(4, party+"3")]
        self.assertEqual(list(report.parties(lines, 1, 3, 5)), [{"1", "2", "3"}])
        with self.assertRaises(ValueError):
            report.parties(lines[:1], 1, 3, 5)
        with self.assertRaises(ValueError):
            report.parties([lines[0], line(4, party+"2")], 1, 3, 5)

    def test_only_named_riders_within_the_same_clock(self):
        teams = {(4, 10): {"1": RIDER, "2": MUSKET}, (12, 11): {"3": RIDER}}
        deaths = [(True, 6, dict(unit=RIDER, id="4")),
                  (False, 8, dict(unit=MUSKET, killer="1:"+RIDER+":s", last="5", id="18")),
                  (False, 9, dict(unit=MUSKET, killer="2:"+RIDER+":s", last="6", id="19")),
                  (False, 10, dict(unit=MUSKET, killer="1:"+RIDER+":s", last="7", id="20"))]
        hits = [(5, dict(x=1, y=4, source=str(i))) for i in range(1, 8)]
        out = report.cavalry(teams, [{"1", "2", "3", "4"}], deaths, hits, 3, 10, 1)
        self.assertEqual((out["largest_march"], out["largest_party"], out["peak_hitting"]), (1, 2, 3))
        self.assertEqual((out["riders_lost"], out["soldier_kills"]), (1, 1))


if __name__ == "__main__":
    unittest.main()
