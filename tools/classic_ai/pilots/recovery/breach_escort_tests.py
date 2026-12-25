"""Verify the departure roster, damage sources and end of a siege raid."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import breach_escort as escort


def event(ms, action, seat=1):
    return f"EE-AI {ms} p{seat} {action} | f=95 w=100"


def trace(ms, msg):
    return event(ms, "next next.print classic_lua "+msg)


def departure():
    return [trace(10, "party.sent id=21 n=4 phase=5 members=91,92,93"),
            trace(10, "party.sent id=21 n=4 phase=5 members=94"),
            event(20, "cp unit.death id=94 unit=foot last=35 killer=2:foot:s"),
            trace(25, "party.swap id=21 old=93 new=95")]


def score(log):
    with patch.object(escort, "classes", return_value={"18": "b_guard_tower_bronze", "9": "b_wall_bronze"}):
        return escort.audit(log, 1, 21, 91, 30, 150, dict(gun=120, foot=55, citizen=45))


class SiegeRaid(unittest.TestCase):
    def test_regular_roster_uses_all_chunks_and_excludes_removals_and_later_replacements(self):
        lines = [event(1, "next next.print group id=3 task=attack units=3"),
                 event(1, "next next.print group.roster id=3 units=61,62"),
                 event(1, "next next.print group.roster id=3 units=63"),
                 event(2, "cp unit.death id=62 unit=foot"),
                 event(5, "next next.print group id=3 task=attack units=1"),
                 event(5, "next next.print group.roster id=3 units=77")]
        self.assertEqual(escort.regular_roster(lines, 1, 3, 61, 5), (1, {"61", "63"}))
        for log, gun, end in ((lines, 62, 5), (lines[:2], 61, 5), (lines, 77, 46000),
                              (lines[:2]+[lines[1].replace("61,62", "61")], 61, 5)):
            with self.assertRaisesRegex(ValueError, "pre-save"):
                escort.regular_roster(log, 1, 3, gun, end)

    def test_regular_army_follows_one_gun_and_keeps_other_losses_separate(self):
        lines = [event(40, "combat hit source=61 victim=22 owner=2 x=7 y=4 hp=6"),
                 event(49, "combat hit source=22 victim=61 owner=1 x=7 y=4 hp=4", 2),
                 trace(52, "fort.draw group=3 gun=61"),
                 trace(53, "fort.draw group=9 gun=62"),
                 event(80, "combat hit source=61 victim=22 owner=2 x=7 y=4 hp=9"),
                 event(84, "cp building.lost unit=b_gate_bronze id=22 last=61 last_owner=1 built=1", 2),
                 event(85, "cp building.lost unit=b_guard_tower_middle id=23 last=61 last_owner=1 built=0", 2),
                 event(87, "cp unit.death id=62 unit=gun_siege_a last=27 killer=2:b_guard_tower_middle:t"),
                 event(88, "cp unit.death id=27 unit=foot last=61 killer=1:gun_siege_a:s", 2),
                 event(90, "cp unit.death id=61 unit=gun_siege_a last=28 killer=2:foot:s")]
        report = escort.field(lines, 1, 3, 61, 48, 90, {"gun_siege_a": 200, "foot": 45}, (35, {"61", "62"}))
        self.assertEqual((report["party_cost"], report["party_tower"], report["party_damage"]), (200, 1, 9))
        self.assertIsNone(report["lost_ms"])
        self.assertEqual((report["moves"], report["moved_ms"], report["gun_received"], report["gun_dealt"]),
                         (1, 52, 4, 9))
        self.assertEqual((report["guns_lost"], report["army_lost"], report["enemy_lost"]), (1, 200, 45))
        self.assertEqual((report["towers"], report["barriers"], report["tower_losses"]), (0, 1, 1))
        self.assertEqual((report["foundations"], report["gun_foundations"], report["gun_towers"]), (1, 1, 0))

    def test_repairs_only_during_fire_at_the_same_guard_tower(self):
        def repair(t, target=22, result="ok", seat=2):
            return event(t, f"next next.cmd repair n=1 a={target} b=0 result={result}", seat)
        hit = "combat hit source=61 victim=22 owner=2 hp=70"
        lines = [repair(2), event(3, hit), repair(4), repair(5, 23), repair(6, seat=1),
                 repair(7, result="rejected"), event(8, hit), repair(9),
                 event(10, "cp building.lost unit=b_guard_tower_middle id=22 last=61 last_owner=1 built=1", 2)]
        r = escort.field(lines, 1, 3, 61, 1, 11, {}, (0, {"61"}))
        self.assertEqual((r["repair_orders"], r["gun_to_tower"], r["gun_towers"], r["foundations"]),
                         (1, 140, 1, 0))

    def test_later_tower_identification_belongs_to_one_combat_window(self):
        lines = [trace(1, "fort.withdraw group=3 target=20 n=2"),
                 event(2, "combat hit source=20 victim=61 owner=1 hp=200", 2),
                 event(4, "combat hit source=61 victim=22 owner=2 hp=70"),
                 event(5, "combat hit source=61 victim=23 owner=2 hp=60"),
                 event(6, "combat hit source=20 victim=62 owner=1 hp=10", 2),
                 event(7, "combat hit source=20 victim=63 owner=1 hp=30", 2),
                 event(8, "combat hit source=22 victim=61 owner=1 hp=5", 2),
                 trace(9, "fort.reply group=3 target=22"),
                 trace(10, "fort.reform group=3 target=22"),
                 trace(11, "fort.stand group=4 target=22"),
                 trace(12, "fort.volley group=3 target=23 type=b_wall_stone"),
                 trace(13, "fort.reply group=3 target=23")]
        r = escort.field(lines, 1, 3, 61, 3, 13, {}, (1, {"61", "62"}))
        self.assertEqual((r["gun_dealt"], r["gun_to_tower"]), (130, 70))
        self.assertEqual((r["towers_firing"], r["tower_to_party"]), (2, 15))
        self.assertEqual((r["reforms"], r["responses"], r["withdrawn"]), (1, 1, 0))

    def test_score_the_same_members_after_disband_and_upgrades(self):
        data = departure()+[
            event(30, "next next.cmd build n=1 a=18 b=26 result=ok", 2),
            event(36, "combat hit source=26 victim=95 owner=1 hp=15", 2),
            trace(41, "party.swap id=21 old=91 new=96"),
            trace(51, "fort.withdraw group=21 gun=96 hit=95 target=26 n=1 at=36,45"),
            trace(52, "fort.regroup group=22 gun=90"),
            event(60, "next next.print group flee id=21 enemy=700 own=300"),
            trace(70, "army.raid done ms=60 sent=4 back=3 why=fled task=retreat"),
            event(85, "cp unit.death id=95 unit=foot killer=2:b_guard_tower_bronze:t last=26"),
            event(91, "cp unit.death id=96 unit=gun killer=2:foot:s last=27"),
            event(99, "combat hit source=96 victim=26 owner=2 hp=120"),
            event(99, "cp building.lost id=26 unit=b_guard_tower_bronze last=96 last_owner=1 built=1", 2),
            event(111, "combat hit source=92 victim=42 owner=2 hp=19"),
            event(111, "next next.death id=42 unit=citizen killer=1:foot:s x=5 y=6", 2),
            event(112, "cp unit.death id=43 unit=foot killer=1:foot:s last=80", 2),
            event(150, "cp unit.death id=92 unit=foot killer=2:foot:s last=27")]
        r = score(data)
        self.assertEqual((r["alive"], r["gun"], r["lost_ms"], r["killer"]), (3, "96", 91, "2:foot:s"))
        self.assertEqual((r["fled_ms"], r["release_ms"], r["reason"]), (60, 70, "fled"))
        self.assertEqual((r["dead"], r["price"], r["kills"], r["killed_price"]), (2, 175, 1, 45))
        self.assertEqual((r["enemy_worker_cost"], r["enemy_lost"]), (45, 55))
        self.assertEqual(r["citizen_kills"], 1)
        self.assertEqual((r["escort_losses"], r["escort_hp"], r["escort_hits"]), (1, 15, 1))
        self.assertEqual((r["ordered"], r["withdrawals"], r["regroups"]), (1, 1, 0))
        self.assertEqual((r["towers"], r["finished"], r["gun_on_tower"], r["first"]), (1, 1, 120, 99))

    def test_do_not_count_a_rejected_build_a_wall_or_an_unfinished_tower(self):
        r = score(departure()+[
            event(29, "next next.cmd build n=1 a=18 b=25 result=fail", 2),
            event(29, "next next.cmd build n=1 a=9 b=24 result=ok", 2),
            event(32, "combat hit source=25 victim=92 owner=1 hp=55", 2),
            event(35, "combat hit source=91 victim=24 owner=2 hp=48"),
            trace(40, "fort.volley group=21 target=26 type=b_guard_tower_bronze"),
            event(45, "combat hit source=91 victim=26 owner=2 hp=75"),
            event(45, "cp building.lost id=26 unit=b_guard_tower_bronze last=91 last_owner=1 built=0", 2),
            event(65, "cp building.lost id=24 unit=b_wall_bronze last=91 last_owner=1 built=1", 2)])
        self.assertEqual((r["buildings"], r["finished"], r["towers"], r["escort_hits"]), (2, 0, 0, 0))
        self.assertEqual((r["volley"], r["first"], r["wall_damage"], r["tower_damage"]), (40, 45, 48, 75))

    def test_worker_credit_requires_exact_victim_source_and_time_on_map(self):
        r = score(departure()+[
            event(31, "combat hit source=91 victim=11 owner=2 hp=6"),
            event(31, "next next.death unit=citizen x=-10000 y=-10000 killer=1:gun:s id=11", 2),
            event(33, "combat hit source=92 victim=12 owner=2 hp=4"),
            event(33, "next next.death id=13 unit=citizen killer=1:foot:s x=6 y=2", 2),
            event(34, "next next.death id=12 unit=citizen killer=1:foot:s x=6 y=2", 2),
            event(35, "combat hit source=91 victim=15 owner=2 hp=3"),
            event(35, "combat hit source=46 victim=15 owner=2 hp=6"),
            event(35, "next next.death id=15 unit=citizen killer=1:foot:s x=6 y=2", 2)])
        self.assertEqual((r["enemy_worker_cost"], r["kills"], r["citizen_kills"]), (135, 0, 0))

    def test_only_named_changes_to_one_arm(self):
        with TemporaryDirectory() as temp:
            scripts = Path(temp)
            for engine in escort.duel.ENGINES:
                (scripts/engine).mkdir()
                for module in ("siege", "army", "trial_groups", "militia"):
                    (scripts/engine/(module+".lua")).write_text("-- base")
            (scripts/"ais.json").write_text("{}")
            digest = escort.duel.copper.digest
            info = dict(scripts=escort.duel.pair.fingerprint(scripts), manifest=digest(scripts/"ais.json"))
            enemy, us = [scripts/name for name in escort.duel.ENGINES]
            (us/"militia.lua").write_text("-- dispatch")
            guard = dict(militia_code=digest(us/"militia.lua"), group_code=digest(us/"trial_groups.lua"))
            escort.verify_scripts(info, guard, 2, scripts, militia=True)
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, guard, 2, scripts)
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, guard | dict(siege_code=digest(us/"siege.lua")), 2, scripts, militia=True)
            (us/"militia.lua").write_text("-- base")
            (us/"siege.lua").write_text("-- new")
            detail = dict(siege_code=digest(us/"siege.lua"), group_code=digest(us/"trial_groups.lua"))
            escort.verify_scripts(info, detail, 2, scripts)
            (us/"army.lua").write_text("-- clock")
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 2, scripts)
            detail["raid_code"] = digest(us/"army.lua")
            escort.verify_scripts(info, detail, 2, scripts)
            replacement = scripts/"trial.lua.txt"
            replacement.write_text("-- keep orders")
            (us/"trial_groups.lua").write_text(replacement.read_text())
            detail["group_code"] = digest(replacement)
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 2, scripts)
            escort.verify_scripts(info, detail, 2, scripts, replacement)
            replacement.write_text("-- different")
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 2, scripts, replacement)
            replacement.write_text("-- keep orders")
            (enemy/"army.lua").write_text("-- clock")
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 2, scripts, replacement)

    def test_only_a_siege_change_with_no_private_groups(self):
        with TemporaryDirectory() as temp:
            scripts = Path(temp)
            digest = escort.duel.copper.digest
            us = scripts/escort.duel.ENGINES[0]
            us.mkdir()
            (scripts/"ais.json").write_text("{}")
            (us/"army.lua").write_text("-- army")
            (us/"siege.lua").write_text("-- original")
            info = dict(scripts=escort.duel.pair.fingerprint(scripts), manifest=digest(scripts/"ais.json"))
            (us/"siege.lua").write_text("-- pilot")
            detail = dict(siege_code=digest(us/"siege.lua"), group_code=None)
            escort.verify_scripts(info, detail, 1, scripts)
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 1, scripts, us/"army.lua")
            detail["group_code"] = "undeclared"
            with self.assertRaises(ValueError):
                escort.verify_scripts(info, detail, 1, scripts)

    def test_longer_replay_must_preserve_events_as_well_as_ticks(self):
        with TemporaryDirectory() as temp:
            a, b = Path(temp)/"short", Path(temp)/"long"
            for folder, stop, data in ((a, 100, "first"), (b, 200, "first second")):
                (folder/"scripts").mkdir(parents=True)
                (folder/"scripts/army.lua").write_text("-- same")
                info = dict(seed=8, seat=1, save="s", at_ms=11, end_ms=stop, group_code="a", siege_code="b")
                (folder/"branch.json").write_text(json.dumps(info))
                (folder/"ticks").write_text(data)
                (folder/"game.log").write_text(data)
            with patch.object(escort.duel.copper, "compare", return_value=7):
                self.assertEqual(escort.verified_prefix(a, b), 7)
                (a/"game.log").write_text("other")
                with self.assertRaisesRegex(ValueError, "game.log"):
                    escort.verified_prefix(a, b)
                with self.assertRaisesRegex(ValueError, "not a longer run"):
                    escort.verified_prefix(b, a)

    def test_missing_swapped_or_unrelated_members_and_raid_times(self):
        cases = [departure()[:1],
                 [trace(10, "party.sent id=21 n=1 phase=5 members=94")],
                 departure()+[trace(44, "party.swap id=21 old=94 new=18")],
                 departure()+[trace(44, "party.swap id=21 old=95 new=93")],
                 departure()+[trace(71, "army.raid done ms=61 sent=6 back=3 why=time task=raid")]]
        for lines in cases:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                score(lines+[trace(121, "fort.regroup group=21 gun=91")])


if __name__ == "__main__":
    unittest.main()
