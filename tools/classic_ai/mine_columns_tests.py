"""Column credits should survive upgrades without crediting unrelated losses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_columns as audit
from mine_deliveries_tests import order, deposit


def event(ms, text):
    return f"EE-AI {ms} p1 next next.print classic_lua {text}"


def fixture(reference=False):
    lines = [
        event(100, "supply.mines kind=gold want=9 assigned=0 limit=6 from=12,15 orders=0 "
                   "omitted=0 sites=42:30,10:0:enemy/43:41,10:0:enemy"),
        order(200, 3, patch=43).replace("p1", "p2"),
        deposit(300, 3).replace("p1", "p2"),
        order(309000, 4, patch=42),
        deposit(310000, 3, amount=13).replace("p1", "p2"),
    ]
    if not reference:
        lines.append(event(320000, "strategy.metal id=14 enemy=2 guns=2 kind=gold ore=42 at=30,10 "
                                  "building=90 target=32,10 prior=67,37"))
    lines.extend([
        event(320000, "army.march id=14 n=2 at=1 ids=5:gun_siege04_catapult"),
        event(320000, "army.march id=14 n=2 at=2 ids=6:inf04_phalanx"),
        event(320010, "army.swap id=14 old=5 new=15 type=gun_siege06_trebuchet"),
        "EE-AI 320020 p1 combat hit source=15 victim=90 owner=2 x=32 y=10 hp=30",
        "EE-AI 320030 p1 combat hit source=6 victim=93 owner=1 x=41 y=10 hp=25",
        "EE-AI 320040 p1 combat hit source=5 victim=94 owner=2 x=41 y=10 hp=12",
        "EE-AI 320050 p1 combat hit source=15 victim=92 owner=2 x=36 y=10 hp=28",
        "EE-AI 320060 p1 combat hit source=21 victim=91 owner=2 x=40 y=10 hp=16",
        "EE-AI 320060 p2 cp building.lost id=91 unit=b_guard_tower_middle x=40 y=10 last=21 last_owner=1 hp=16 built=1",
        "EE-AI 320070 p1 combat hit source=15 victim=92 owner=2 x=41 y=10 hp=12",
        "EE-AI 320070 p2 cp building.lost id=92 unit=b_town_center x=41 y=10 last=15 last_owner=1 hp=12 built=1",
        "EE-AI 320080 p1 combat hit source=6 victim=90 owner=2 x=32 y=10 hp=10",
        "EE-AI 320080 p2 cp building.lost id=90 unit=b_settlement x=32 y=10 last=6 last_owner=1 hp=10 built=1",
        "EE-AI 320090 p2 cp building.lost id=95 unit=b_farm x=29 y=10 last=15 last_owner=2",
        event(320100, "supply.mines kind=gold want=9 assigned=0 limit=6 from=12,15 orders=0 "
                      "omitted=0 sites=44:39,10:0:enemy"),
        deposit(320400, 4), deposit(380000, 4), deposit(380001, 4),
        "EE-GAME 381000 p1 sample epoch=3",
        "EE-GAME 381000 p2 sample epoch=3",
    ])
    return lines


class MineColumns(unittest.TestCase):
    def test_only_sites_known_at_launch(self):
        target, other = audit.compare(fixture(), 1, 1)
        self.assertEqual((target["patch"], other["patch"]), (42, 43))
        self.assertEqual((target["our_delivered"], target["our_later"]), (38, 19))
        self.assertEqual(other["their_before"], 13)
        self.assertEqual((target["objective_hits"], target["objective_finished"]), (2, 1))
        self.assertEqual((other["hits"], other["siege_hits"]), (2, 2))
        self.assertEqual((other["player_buildings"], other["column_buildings"]), (2, 1))
        self.assertEqual((other["towers"], other["drops"]), (0, 1))
        self.assertEqual(target["player_buildings"], 1)

    def test_departure_without_matching_lethal_hit_is_excluded(self):
        for old, new in [("320070 p2", "320071 p2"), ("last_owner=1 hp=12", "last_owner=1 hp=13")]:
            with self.subTest(old=old):
                lines = [line.replace(old, new) for line in fixture()]
                self.assertEqual(audit.compare(lines, 1, 1)[1]["column_buildings"], 0)
        lines = [line.replace("hp=12 built=1", "hp=12 built=0") for line in fixture()]
        site = audit.compare(lines, 1, 1)[1]
        self.assertEqual((site["foundations"], site["drops"]), (1, 0))

    def test_first_order_in_candidate_only(self):
        rows = audit.compare(fixture(), 1, 1, fixture(True))
        self.assertEqual([row["policy"] for row in rows], ["current"]*2 + ["previous"]*2)

    def test_wrong_roster_or_mismatched_receipts(self):
        for old, new in [("6:inf04", "7:inf04"), ("amount=13", "amount=12"),
                         ("at=2 ids=", "at=3 ids="), ("43:41,10", "43:41,11")]:
            with self.subTest(old=old), self.assertRaises(ValueError):
                audit.compare(fixture(), 1, 1, [line.replace(old, new) for line in fixture(True)])

    def test_checks_both_teams_before_departure(self):
        for line in [order(50, 7).replace("p1", "p2"), "EE-GAME 50 p1 sample epoch=2"]:
            with self.subTest(line=line), self.assertRaisesRegex(ValueError, "different commands"):
                audit.compare(fixture(), 1, 1, [line] + fixture(True))
        current = fixture()
        current.insert(6, order(320000, 8))
        self.assertTrue(audit.compare(current, 1, 1, fixture(True)))

    def test_incomplete_data(self):
        with self.assertRaisesRegex(ValueError, "missing deposit"):
            audit.compare([x for x in fixture() if "p2 - deposit" not in x], 1, 1)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            audit.compare(fixture(), 1, 2)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            audit.compare(fixture(), 1, 1, fixture(True)[:-1])
        with self.assertRaisesRegex(ValueError, "objective"):
            audit.compare(fixture(True), 1, 1)
        with self.assertRaisesRegex(ValueError, "formation"):
            audit.compare([x for x in fixture() if "at=2 ids=" not in x], 1, 1)

    def test_distance_boundary(self):
        sites = {42: ("iron", 12, 10), 31: ("gold", 20, 10)}
        self.assertEqual(audit.closest(sites, 16, 10), 31)
        self.assertEqual(audit.closest(sites, 28, 10), 31)
        self.assertIsNone(audit.closest(sites, 29, 10))
        self.assertIsNone(audit.closest(sites, -1, -1))


if __name__ == "__main__":
    unittest.main()
