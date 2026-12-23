"""Make sure placement reports use the same sites and seats as the foundations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from field_safety import reports


def event(t, text, seat=2):
    return f"EE-AI {t} p{seat} next next.print classic_lua granary.{text} | f=1 w=2 s=3 g=4 i=5"


CHECK = "probe x=50 y=66 plots=8 town=67,80 recent=0 enemy=8 center=1"
SITE = "site x=50 y=66 plots=8"
THREAT = "threat x=50 y=66 armed=4 fixed=1 boats=2 latest=6 distance2=16"


class FieldChecks(unittest.TestCase):
    def test_origin_of_enemy_influence(self):
        safe = CHECK.replace("center=1", "center=0").replace("enemy=8", "enemy=0")
        lines = [event(7, THREAT), event(7, CHECK + " home=0"), event(7, SITE),
                 event(8, safe + " home=1"), event(8, SITE)]
        a, b = reports(lines, 2, 10, threats=True)
        self.assertEqual((a[1]["fixed"], a[1]["boats"], a[1]["home"]), (1, 2, 0))
        self.assertIsNone(b[1]["armed"])
        unseen = "threat x=50 y=66 armed=0 fixed=0 boats=0 latest=-1 distance2=999"
        c, = reports([event(7, unseen)] + lines[1:3], 2, 10, threats=True)
        self.assertEqual(c[1]["armed"], 0)
        for bad in (lines[1:], lines[:1], lines[:1] + lines[3:],
                    [event(6, THREAT)] + lines[1:], [event(7, THREAT.replace("50", "51"))] + lines[1:],
                    [event(7, THREAT.replace("fixed=1", "fixed=3"))] + lines[1:]):
            with self.subTest(lines=bad), self.assertRaises(ValueError):
                list(reports(bad, 2, 10, threats=True))

    def test_normal_site_matches_its_own_check(self):
        lines = [event(3, SITE, 1), event(5, SITE + " relief=1"),
                 event(7, CHECK), event(7, SITE), event(9, CHECK)]
        result, = reports(lines, 2, 8)
        self.assertEqual(result, (7, dict(x=50, y=66, plots=8, recent=0, enemy=8, center=1)))

    def test_bad_or_missing_pairs(self):
        for lines in [[event(7, CHECK)], [event(7, SITE)],
                      [event(7, CHECK), event(7, CHECK), event(7, SITE)],
                      [event(7, CHECK), event(8, SITE)],
                      [event(7, CHECK), event(7, SITE.replace("50", "51"))],
                      [event(7, CHECK.replace("recent=0", "recent=1")), event(7, SITE)],
                      [event(7, CHECK.replace("center=1", "center=2")), event(7, SITE)]]:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(reports(lines, 2, 10))


if __name__ == "__main__":
    unittest.main()
