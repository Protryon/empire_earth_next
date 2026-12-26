"""Require the diverting and returning parties to supply exactly the advertised escorts."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_transfers as transfers


def note(ms, body):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=10 w=20 s=30 g=40 i=50"


class Transfer(unittest.TestCase):
    def test_wall_damage_needs_both_a_known_target_and_a_rostered_gun(self):
        lines = [
            note(30, "fort.volley target=44 type=b_wall_bronze"),
            note(31, "fort.volley target=45 type=b_gate_copper"),
            note(31, "fort.volley target=46 type=b_guard_tower_bronze"),
            note(32, "fort.volley target=47 type=b_wall_bronze"),
            "EE-AI 31 p1 combat hit source=1 victim=45 owner=2 hp=44",
            "EE-AI 31 p1 combat hit source=2 victim=44 owner=2 hp=9",
            "EE-AI 31 p1 combat hit source=1 victim=46 owner=2 hp=22",
        ]
        ids = transfers.wall_targets(lines, 1, 30, 32)
        self.assertEqual(ids, {"44", "45"})
        self.assertFalse(transfers.wall_targets(lines, 2, 30, 32))
        team = {"1": "gun_siege04_catapult", "2": "inf04_phalanx"}
        stats = transfers.march.fight(lines, 1, team, 30, 32, {}, walls=ids)
        self.assertEqual((stats["dealt"], stats["gun_damage"], stats["wall_damage"]), (75, 66, 44))

    redirect = [
        note(21000, "raid.help id=9 phase=wait guns=2 crew=1 joined=2 available=9"),
        note(22000, "army.march id=9 n=5 at=1 ids=1:gun_siege04_catapult,2:gun_siege04_catapult,3:inf04_phalanx"),
        note(22000, "army.march id=9 n=5 at=4 ids=4:inf04_phalanx,5:inf04_phalanx"),
        note(22000, "army.roster id=9 units=1,2,3,4,5"),
    ]

    @staticmethod
    def raid(at):
        return [note(at, "party.sent id=12 n=4 members=4,5"), note(at, "party.sent id=12 n=4 members=6,7")]

    def test_release_follows_the_verified_original_column(self):
        original = self.redirect[1:]
        release = note(22000, "army.gun_pool id=9 ready=5 guns=2 crew=3 units=1,2,3,4,5")
        info, team = transfers.transfer(original, [release], 1, 22000, "poolGuns")
        self.assertEqual((info["guns"], info["crew"], list(team)), (2, 3, list("12345")))
        for old, new in (("22000", "22001"), ("1,2", "2,1"), ("9 ", "7 "),
                         ("ready=5", "ready=4"), ("guns=2 crew=3", "guns=1 crew=4")):
            with self.assertRaises(ValueError):
                transfers.pooled(original, [release.replace(old, new)], 1, 22000)

    def test_transfer_when_the_original_raid_would_have_left(self):
        info, team = transfers.transfer(self.raid(21000), self.redirect, 1, 21000, "helpBattery")
        self.assertEqual((info["joined"], info["march_ms"], info["guns"]), (2, 22000, 2))
        self.assertEqual(set(team), set("12345"))

    def test_late_departure_excludes_the_gun_trained_after_transfer(self):
        later = [line.replace("22000", "79000").replace("n=5 ", "n=6 ") for line in self.redirect]
        later[-2] = later[-2].replace("5:inf04_phalanx", "5:inf04_phalanx,9:gun_siege04_catapult")
        later[-1] = later[-1].replace("3,4,5", "3,4,5,9")
        roles = ["gun_siege04_catapult"]*2 + ["inf04_phalanx"]*3
        seen = [note(21000, f"army.handoff id=9 at={i} unit={i} name={kind}") for i, kind in enumerate(roles, 1)]
        info, team = transfers.transfer(self.raid(21000), later, 1, 21000, "helpBattery", observed=seen)
        self.assertEqual((info["march_ms"], info["guns"], set(team)), (79000, 2, set("12345")))
        for bad in (None, [], seen[1:], seen[:-1], [s.replace("unit=2", "unit=1") for s in seen],
                    [s.replace("unit=5", "unit=7") for s in seen], [s.replace("name=inf", "name=cav") for s in seen]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                transfers.transfer(self.raid(21000), later, 1, 21000, "helpBattery", observed=bad)

    def test_observer_only_runs_once_at_the_existing_transfer(self):
        mark = "                    g.raid_help = true\n"
        self.assertEqual(transfers.observe(mark).count("army.handoff "), 1)
        for wrong in ("", mark + mark, transfers.observe(mark)):
            with self.assertRaises(ValueError):
                transfers.observe(wrong)

    def test_transfer_from_a_party_that_has_already_turned_back(self):
        old = self.raid(10000) + [note(21000, "army.raid done ms=11000 sent=4 back=4 why=nowhere task=raid")]
        info, team = transfers.transfer(old, old + self.redirect, 1, 21000, "backBattery")
        self.assertEqual((info["raid_at_ms"], info["party"], set(team)), (10000, 4, set("12345")))
        for change in (old[-1].replace("nowhere", "fled"), old[-1].replace("11000", "12000")):
            with self.assertRaises(ValueError):
                transfers.transfer(old, [*old[:2], change, *self.redirect], 1, 21000, "backBattery")
        with self.assertRaisesRegex(ValueError, "different abort"):
            transfers.transfer(old, [old[0], old[1].replace("6,7", "6,8"), old[2], *self.redirect],
                               1, 21000, "backBattery")

    def test_reject_later_recruits_missing_escorts_and_unrelated_decisions(self):
        for before, after in [("22000", "27000"), ("joined=2", "joined=1"), ("crew=1", "crew=2"),
                              ("5:inf04_", "8:inf04_")]:
            with self.subTest(before=before), self.assertRaises(ValueError):
                transfers.transfer(self.raid(21000), [x.replace(before, after) for x in self.redirect],
                                   1, 21000, "helpBattery")
        with self.assertRaisesRegex(ValueError, "first changed raid"):
            transfers.transfer([], self.redirect, 1, 20999, "helpBattery")

    def test_reject_a_second_party_or_a_repeated_member(self):
        first, second = self.raid(21000)
        for lines in ([first], [first, first], [first, second.replace("id=12", "id=13")]):
            with self.assertRaises(ValueError):
                transfers.party(lines, 1, 21000)


if __name__ == "__main__":
    unittest.main()
