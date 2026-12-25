"""Separate the decision, command, arrival and impact clocks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reinforcements as r


def unit(t, player, uid, name, due=""):
    return f"debugstring EE-AI {t} p{player} next next.print battle.unit id={uid} type={name}{due}"


def hit(t, uid):
    return f"EE-AI {t} p2 combat hit source={uid} victim=10 owner=1 hp=20"


class Clocks(unittest.TestCase):
    def test_experiment_panels_keep_the_same_seat_and_schedule(self):
        for panel, count in (("trickle",18), ("bronze",60), ("mixed",36), ("town",72),
                             ("stable",54), ("short",36)):
            with self.subTest(panel=panel):
                cases = r.schedule(panel)
                self.assertEqual(len(cases), 2*count)
                keys = {r.replace(b, response="hunt").encounter() for b in cases}
                self.assertEqual(len(keys), count)
                self.assertEqual(len({b.encounter() for b in cases}), 2*count)
                self.assertTrue(all(not b.arrivals or max(b.arrivals)+3 < r.PANELS[panel] for b in cases))

    def test_wait_then_attack(self):
        trace = [unit(100, 1, 10, r.s.GUN), unit(100, 2, 20, r.s.TOWER),
                 unit(100, 2, 21, r.s.LANCER), unit(100, 2, 22, r.s.BARRACKS),
                 "EE-AI 11000 p2 next next.print classic_lua siege.wait target=10 pool=1 elapsed=0",
                 hit(12000, 20),
                 "EE-AI 14000 p2 cp building.lost id=20",
                 "EE-AI 14001 p2 cp building.lost id=22",
                 unit(15000, 2, 23, r.s.LANCER, " due=14900"),
                 "EE-AI 17000 p2 next next.print classic_lua siege.wave target=10 pool=2 ready=2 elapsed=6000",
                 "EE-AI 17000 p2 next next.cmd attack a=10 n=2 first=21 result=ok",
                 "EE-AI 17000 p2 next next.print classic_lua siege.respond target=10 sent=2 cavalry=2",
                 hit(18000, 21), hit(19500, 21), hit(28000, 23),
                 "EE-AI 34500 p2 cp building.lost id=88"]
        a = r.contact(trace, 2, 30000)
        self.assertEqual((a["first_release"], a["release_pair"], a["first_release_ms"]), (2, 1, 17000))
        self.assertEqual((a["mobile_contact_ms"], a["mobile_hitters"], a["early_hitters"]), (18000, 2, 1))
        self.assertEqual((a["arrived"], a["first_backup_ms"]), (1, 15000))
        self.assertEqual((a["waiting_guards"], a["waiting_buildings"]), (0, 1))
        self.assertIsNone(r.contact(trace, 2, 17500)["mobile_contact_ms"])
        with self.assertRaisesRegex(ValueError, "battery"):
            r.contact(trace[1:], 2, 30000)

    def test_defender_gain_and_failed_contacts(self):
        a = dict.fromkeys(r.TOTALS, 0) | dict(mobile_contact_ms=None, total_net=80)
        b = a | dict(mobile_contact_ms=35000, total_net=-10)
        base, trial = r.summarize([(a, b), (a, a)], "all", "fixed")
        self.assertEqual((base["contact"], base["median_hit_ms"]), (0, None))
        self.assertEqual((trial["contact"], trial["median_hit_ms"]), (1, 35000))
        self.assertEqual((trial["better"], trial["defense_gain"], trial["median_gain"]), (1, 90, 45))


if __name__ == "__main__":
    unittest.main()
