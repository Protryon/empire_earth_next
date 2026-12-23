import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_launches


def say(t, s, p=2):
    return f"EE-AI {t} p{p} next next.print {s} | f=50 w=2"


def attack(ms, group, first, hit=0, threat=0, army=40):
    offer = f"classic_lua guard.launch n=14 pool=16 hit={hit} threat={threat} army={army} state=fighting"
    ids = ",".join(str(i) for i in range(first, first + 14))
    return [say(ms, offer), say(ms, f"classic_lua party.sent id={group} n=14 phase=2 members={ids}"),
            say(ms, "classic_lua army.raid sent=14 enemy=1 town=4,7 pool=2")]


class Launches(unittest.TestCase):
    def test_relaunch_matches_two_decisions(self):
        lines = attack(70000, 1, 5, hit=63890, threat=39)
        lines.extend([say(71000, "group flee id=1 enemy=50 own=7"),
                      say(120000, "classic_lua army.raid done ms=50000 sent=14 back=10 why=fled task=retreat")])
        lines.extend(attack(125000, 2, 10, threat=11))
        a, b = raid_launches.launches(lines, 2, 130000)
        self.assertEqual((a["hit_age_ms"], a["with_reserve"], a["previous"]), (6110, 0, ""))
        self.assertEqual((b["with_reserve"], b["same_ids"], b["gap_ms"]), (11, 9, 5000))
        self.assertEqual((b["previous"], b["previous_enemy"], b["previous_own"]), ("fled", 50, 7))

    def test_require_matching_offers(self):
        lines = attack(72000, 5, 6)
        for changed in (lines[1:], lines[:1], [lines[0], *lines], attack(72000, 5, 6, hit=12000),
                        [lines[0].replace("p2", "p1"), *lines[1:]], attack(72000, 5, 6, threat=40)):
            with self.assertRaises(ValueError):
                list(raid_launches.launches(changed, 2, 72500))
        self.assertEqual(list(raid_launches.launches(lines, 2, 71000)), [])


if __name__ == "__main__":
    unittest.main()
