"""An unrelated naval request or simultaneous raid must not make a march look better supplied."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_columns as columns


def event(ms, text):
    return f"EE-AI {ms} p1 next next.print classic_lua {text} | f=1 w=3"


class Departures(unittest.TestCase):
    def setUp(self):
        self.plan = event(10, "army.attack id=8 mission=2 target=2 size=10 held=2 slots=8 goal=88")
        self.launch = [
            event(25, "army.march id=8 n=2 at=1 ids=14:inf04_phalanx,18:gun_siege04_catapult"),
            event(25, "army.roster id=8 units=14,18"),
        ]

    def test_count_only_earlier_raids_to_the_same_player_and_post_bronze_attacks(self):
        log = [event(9, "army.raid sent=10 enemy=2"), self.plan,
               event(11, "army.raid sent=14 enemy=1"), event(12, "army.raid sent=16 enemy=2"),
               event(14, "army.release id=8"), *self.launch, event(25, "army.raid sent=30 enemy=2")]
        [(summary, roster)] = columns.origins(log, 1, 20, 26)
        self.assertEqual(summary, dict(ms=25, group=8, target=2, request_ms=10, goal=10, held=2,
                                       crew=1, guns=1, wait_ms=15, early=1, raids=1, sent=16))
        self.assertEqual(roster["18"], "gun_siege04_catapult")
        self.assertFalse(list(columns.origins(log, 1, 26, 100)))
        self.assertFalse(list(columns.origins(log, 1, 20, 25)))

    def test_do_not_include_other_domains_or_different_missions(self):
        for plan in (self.plan.replace(" |", " navy |"), self.plan.replace("mission=2","mission=1")):
            self.assertFalse(list(columns.origins([plan,*self.launch], 1, 0, 26)))

    def test_no_duplicate_or_impossible_orders(self):
        for log in ([self.plan]*2, [self.plan.replace("slots=8","slots=9")],
                    [self.plan,*self.launch,event(26, "army.release id=8")],
                    [self.plan,event(20, "army.release id=8"),event(21, "army.release id=8")]):
            with self.assertRaises(ValueError):
                list(columns.origins(log, 1, 0, 27))

    def test_supplement_limits_keep_guards_at_home(self):
        line = event(20, "fort.join group=4 crew=15 guns=1 joined=10 extra=3 hold=6 raid=1")
        self.assertEqual(next(columns.support([line], 1, 21))["added"], 10)
        self.assertFalse(list(columns.support([line], 1, 20)))
        for old,new in (("joined=10","joined=16"),("guns=1","guns=0"),("hold=6","hold=5"),
                        ("extra=3","extra=4"), ("crew=15","crew=6"), ("raid=1","raid=2")):
            with self.subTest(change=old), self.assertRaises(ValueError):
                list(columns.support([line.replace(old,new)], 1, 21))


if __name__ == "__main__":
    unittest.main()
