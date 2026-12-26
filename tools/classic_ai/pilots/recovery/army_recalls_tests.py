"""A moved squad must match the soldiers who came under fire."""
import csv
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import army_recalls as recalls


def note(time, body):
    return f"EE-AI {time} p1 next next.print classic_lua {body} | f=100"


def sample():
    control = [
        note(100, "army.roster id=3 lost=0 at=60,71 units=11,12"),
        note(100, "army.march id=3 n=2 at=1 ids=11:archer,12:inf04_phalanx"),
        "EE-AI 111 p2 combat hit source=95 victim=12 owner=1 x=56 y=69 hp=44 | f=100",
    ]
    trial = control + [
        note(120, "army.recall id=3 n=2 hit=12 by=95 at=56,69"),
        "EE-AI 120 p1 next next.cmd move n=2 a=50 b=52 ids=638cdf32 first=11 result=ok reason=none | f=100",
    ]
    return control, trial


class Recalls(unittest.TestCase):
    def test_close_siege_counts_too(self):
        team = dict.fromkeys(range(16), "inf04_phalanx")
        recalls.unsupported(team)
        for klass in ("inf02_sampson", "siege04_ram", "gun_siege04_catapult", "unknown"):
            with self.subTest(klass=klass), self.assertRaises(ValueError):
                recalls.unsupported(team | {0: klass})
        with self.assertRaises(ValueError):
            recalls.unsupported(team | {16: "inf04_phalanx"})
        with self.assertRaises(ValueError):
            recalls.unsupported({})

    def test_same_crew(self):
        info, team = recalls.crew(sample(), 1, 120)
        self.assertEqual((info["group"], info["departure_ms"], info["hit_ms"]), (3, 100, 111))
        self.assertEqual(team, {"11": "archer", "12": "inf04_phalanx"})

    def test_requires_actual_hit_and_first_order(self):
        left, right = sample()
        for a, b in (("p2", "p1"), ("owner=1", "owner=2"), ("by=95", "by=55"),
                     ("victim=12", "victim=15"), ("hp=44", "hp=0"), (" 111 ", " 99 "),
                     (" 111 ", " 121 "), (" n=2 hit", " n=1 hit"), ("ok", "failed")):
            with self.subTest(change=a), self.assertRaises(ValueError):
                recalls.crew((left, [x.replace(a, b) for x in right]), 1, 120)
        with self.assertRaises(ValueError):
            recalls.contact([right[2], right[3].replace(" 120 ", " 6000 ")], 1, 6000)
        with self.assertRaises(ValueError):
            recalls.crew((left, [note(105, "army.recall id=1")]+right), 1, 120)

    def test_different_departure_and_supported_group(self):
        a, b = sample()
        for stock, trial in ((a, [x.replace("archer", "horse") for x in b]),
                             (a, b[2:]),
                             tuple([x.replace("archer", "gun_siege04_catapult") for x in log] for log in (a, b))):
            with self.assertRaises(ValueError):
                recalls.crew((stock, trial), 1, 120)

    def test_tracks_upgrades_and_counts_returning_members_only_once(self):
        lines = sample()[1] + [
            note(177, "army.returned id=3 n=2 ms=57"),
            note(180, "party.sent id=7 n=2 members=3,4"),
            note(181, "party.sent id=8 n=2 members=11,22"),
            note(196, "party.swap id=8 old=11 new=27"),
            note(210, "party.sent id=9 n=2 members=27,12"),
        ]
        args = (1, 120, 3, 211, {"11": "archer", "12": "inf04_phalanx"})
        self.assertEqual(recalls.return_info(lines, *args),
                         dict(released_ms=177, released=2, first_raid_ms=181, in_first=1, raiders=2))
        self.assertEqual(recalls.return_info(lines, 1, 120, 3, 210, args[-1])["raiders"], 1)
        for text in ("n=3 ms=57", "n=2 ms=56"):
            with self.assertRaises(ValueError):
                recalls.return_info([note(177, "army.returned id=3 "+text)], *args)
        with self.assertRaises(ValueError):
            recalls.return_info(lines+[lines[5]], *args)

    def test_sites_require_verified_unique_pairs(self):
        with tempfile.TemporaryDirectory() as tmp:
            f = Path(tmp)/"score.csv"
            def read(*records):
                with f.open("w") as out:
                    writer = csv.writer(out)
                    writer.writerow("seed seat offset policy order_ms".split())
                    writer.writerows(records)
                return list(recalls.sites([f]))
            a, b = (42, 2, 0, "home", ""), (42, 2, 0, "smallBack", 120)
            self.assertEqual(read(a, b), [(42, 2, 120)])
            self.assertEqual(read(a, b[:-1]+("",)), [])
            for records in [(a,), (b, a), (a, b, a, b), (a, (42, 1, 0, "smallBack", 120)),
                            (a, (42, 2, 5, "smallBack", 120))]:
                with self.assertRaises(ValueError):
                    read(*records)


if __name__ == "__main__":
    unittest.main()
