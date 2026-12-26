"""Only soldiers identified on the march should contribute to the group's exchange."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march


def note(ms, body):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=100 w=200 s=0 g=50 i=100"


class Launch(unittest.TestCase):
    request = note(10, "army.attack id=15 kind=0 mission=2 target=2 size=77 held=0 slots=77")
    mix = note(10, "fort.mix crew=73 changes=15 gun=catapult")
    release = note(50, "army.release id=15 filled=2 cancelled=75")
    roster = note(60, "army.roster id=15 lost=0 at=49,76 units=34,35")
    observe = note(60, "army.march id=15 n=2 at=1 ids=34:archer,35:sword")

    def test_match_same_group_in_both_games_including_cancellations_and_late_releases(self):
        full = [self.mix,self.request,self.release,self.roster]
        ms, group, plan = march.first(full,1)
        self.assertEqual((ms,group,plan["changes"]), (10,"15","15"))
        self.assertEqual(march.issued(full,1,ms,group), (77,60,75,["34","35"]))
        self.assertEqual(march.issued([self.request],1,ms,group), (77,None,None,[]))
        self.assertIsNone(march.first([self.request],1))
        self.assertIsNone(march.first(full,2))
        for lines in ([self.mix], [self.mix,self.request.replace("10 p1","11 p1")],
                      [self.mix,self.mix,self.request], [self.mix,self.request.replace("target=2","target=1")]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                march.first(lines,1)
        for lines in ([self.roster], full+[self.roster], full+[self.release]):
            with self.assertRaises(ValueError):
                march.issued(lines,1,ms,group)

    def test_observed_ids_match_all_chunks_and_other_events_are_unchanged(self):
        def examine(*extra):
            return march.observe([self.request,self.roster], [self.request,*extra,self.roster], 1,
                                 "15", 10, 60, ["34","35"])
        self.assertEqual(examine(self.observe), (2,{"34":"archer","35":"sword"}))
        self.assertEqual(examine(self.observe.replace(",35:sword",""), note(60,"army.march id=15 n=2 at=2 ids=35:sword")),
                         examine(self.observe))
        for old,new in (("at=1","at=2"),("n=2","n=1"),("35:sword","34:sword"),("35:sword","35:-"),
                        ("34:archer","36:archer"),("60 p1","61 p1"),("army.march","army.attack")):
            with self.subTest(old=old,new=new), self.assertRaises(ValueError):
                examine(self.observe.replace(old,new))
        with self.assertRaises(ValueError):
            examine()

    def test_dead_since_previous_group_update_requires_exact_evidence(self):
        death = "EE-AI 60 p1 cp unit.death unit=sword id=35 last=73"
        mark = self.observe.replace("35:sword","35:-")
        old = [self.request,death,self.roster]
        fresh = [self.request,death,mark,self.roster]
        self.assertEqual(march.observe(old, fresh, 1, "15", 10, 60, ["34","35"]), (3,{"34":"archer"}))
        for invalid in ([self.request,mark,death,self.roster], [self.request,death,self.observe,self.roster]):
            with self.assertRaises(ValueError):
                march.observe(old, invalid, 1, "15", 10, 60, ["34","35"])

    def test_price_only_credited_kills_and_losses_and_keep_citizens_separate(self):
        team = {"1":"gun_siege04_catapult", "2":"inf04_phalanx"}
        lines = [
            "EE-AI 19 p1 combat hit source=1 victim=44 owner=2 hp=80",
            "EE-AI 20 p1 combat hit source=3 victim=44 owner=2 hp=30",
            "EE-AI 21 p1 combat hit source=1 victim=44 owner=2 hp=55",
            "EE-AI 21 p2 cp building.lost unit=b_guard_tower_bronze id=44 last=1 built=1",
            "EE-AI 22 p2 cp unit.death unit=horse id=45 last=2",
            "EE-AI 22 p2 cp unit.death unit=horse id=46 last=3",
            "EE-AI 25 p2 combat hit source=47 victim=2 owner=1 hp=31",
            "EE-AI 25 p1 cp unit.death unit=inf04_phalanx id=2 killer=2:b_guard_tower_bronze:s last=47",
            "EE-AI 27 p1 combat hit source=1 victim=48 owner=2 hp=20 x=4 y=8",
            "EE-AI 27 p2 next next.death unit=citizen id=48 x=4 y=8",
            "EE-AI 28 p2 next next.death unit=citizen id=49 x=4 y=8",
            "EE-AI 30 p1 cp unit.death unit=gun_siege04_catapult id=1 killer=2:horse:s last=50",
        ]
        report = march.fight(lines,1,team,20,30,{"horse":120,"inf04_phalanx":60,"citizen":50})
        self.assertEqual(report,dict(dealt=75,taken=31,gun_damage=75,buildings=1,towers=1,guns_lost=0,
                                     by_tower=1,citizens=1,first_hit_ms=1,shooters=1,dead=1,
                                     lost=60,killed=120,exchange=60))

    def test_wall_sections_and_fields_are_separate_from_town_buildings(self):
        team = {"1": "gun_siege04_catapult"}
        losses = ["b_gate_dark", "b_wall_dark", "b_farm", "b_robotic_farm", "b_guard_tower_dark",
                  "b_granary", "b_archery_range"]
        lines = [f"EE-AI 20 p2 cp building.lost unit={u} id={i} last=1 built=1"
                 for i, u in enumerate(losses, 300)]
        lines += [lines[0].replace("built=1", "built=0"), lines[1].replace("last=1", "last=3")]
        result = march.fight(lines, 1, team, 10, 30, {}, structures=True)
        self.assertEqual([result[k] for k in ("buildings", "barriers", "farms", "towers", "other_buildings")],
                         [7, 2, 2, 1, 2])
        self.assertNotIn("barriers", march.fight(lines, 1, team, 10, 30, {}))

    def test_anonymous_upgrades_are_limited_to_raid_and_push_records(self):
        start = {"1": ""}
        for role in ("party", "push"):
            events = [note(5, f"{role}.swap id=4 old=1 new=2"),
                      note(6, f"{role}.swap id=4 old=2 new=3")]
            classes, members = march.members_after_upgrades(events, 1, 4, 4, start)
            self.assertEqual((classes["3"], members["3"]), ("", "1"))
            self.assertEqual(list(march.decisions(events, 1)), [])
        with self.assertRaisesRegex(ValueError, "inconsistent upgrade"):
            march.members_after_upgrades([note(5, "army.swap id=4 old=1 new=2")], 1, 4, 4, start)

    def test_follows_the_same_soldier_when_the_party_disbands(self):
        events = [note(2, "army.swap id=3 old=1 new=2 type=gun_siege06_trebuchet"),
                  "EE-AI 4 p1 combat hit source=2 victim=44 owner=2 hp=22",
                  note(5, "party.swap id=8 old=2 new=3"),
                  "EE-AI 6 p1 combat hit source=3 victim=44 owner=2 hp=13"]
        args = (1, {"1": "gun_siege04_catapult"}, 3, 7, {})
        single = march.fight(events, *args, group=3, departed=1)
        both = march.fight(iter(events), *args, follow=True, departed=1)
        self.assertEqual((single["dealt"], both["dealt"], both["shooters"]), (22, 35, 1))
        with self.assertRaisesRegex(ValueError, "single group"):
            march.fight(events, *args, follow=True, group=3)

    def test_early_fire_and_late_shots_belong_to_one_soldier(self):
        start = {"1": "gun_siege04_catapult"}
        events = [
            note(2, "army.swap id=4 old=1 new=10 type=other"),
            note(5, "army.swap id=3 old=1 new=11 type=other"),
            note(6, "army.swap id=4 old=9 new=12 type=other"),
            "EE-AI 7 p1 combat hit source=2 victim=44 owner=2 hp=29",
            note(8, "army.swap id=4 old=1 new=2 type=gun_siege06_trebuchet"),
            "EE-AI 9 p1 combat hit source=1 victim=44 owner=2 hp=20",
            "EE-AI 10 p2 cp building.lost unit=b_guard_tower_bronze id=44 last=2 built=1",
            "EE-AI 11 p1 cp unit.death unit=gun_siege07_basilisk_cannon id=3 killer=2:horse:s last=50",
            note(13, "army.swap id=4 old=2 new=3 type=gun_siege07_basilisk_cannon"),
        ]
        prices = {"gun_siege07_basilisk_cannon": 220}
        stats = march.fight(events, 1, start, 4, 12, prices, group=4)
        self.assertEqual(march.fight(iter(events), 1, start, 4, 12, prices, group=4), stats)
        self.assertEqual([stats[k] for k in ("shooters", "gun_damage", "towers", "guns_lost", "lost")],
                         [1, 49, 1, 1, 220])
        late = march.fight(events, 1, start, 10, 12, prices, group=4, departed=4)
        self.assertEqual((late["gun_damage"], late["towers"], late["lost"]), (0, 1, 220))
        for invalid in (dict(departed=4), dict(group=4, departed=11)):
            with self.assertRaisesRegex(ValueError, "roster"):
                march.fight(events, 1, start, 10, 12, prices, **invalid)
        self.assertEqual(start, {"1":"gun_siege04_catapult"})
        for changed in ("old=3 new=1", "old=2 new=4", "old=1 new=3", "old=3 new=0"):
            with self.assertRaisesRegex(ValueError, "inconsistent upgrade"):
                march.members_after_upgrades([*events, note(15, f"army.swap id=4 {changed} type=new")],
                                            1, 4, 4, start)


if __name__ == "__main__":
    unittest.main()
