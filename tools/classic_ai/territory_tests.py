"""Check the interpretation and scope of Classic territory observations."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from territory import territory_summary


def log(payload, ms=10, seat=1):
    return f"EE-AI {ms} p{seat} next next.print {payload} | f=10"


class TerritoryTests(unittest.TestCase):
    def test_loss_evidence_uses_victim_owner_and_game_time(self):
        def loss(unit, owner=-1, seat=1, hp=0):
            return f"EE-AI 500 p{seat} cp building.lost unit=b_farm id={unit} built=1 hp={hp} last_owner={owner}"

        def hit(unit, ms, owner=1):
            return f"EE-AI {ms} p2 combat hit source=52 victim={unit} owner={owner} hp=5"

        result = territory_summary([
            hit(1, 249), hit(2, 250), hit(2, 250), loss(3, hp=5), loss(2), loss(1, 2, hp=15),
            loss(4, seat=2), loss(5), loss(6), hit(5, 501), hit(6, 500, owner=3), hit(3, 500),
        ], 1)
        self.assertEqual(result["building_losses"], {"b_farm": {
            "lost": 5, "same_ms_hp_match": 1, "unfinished": 0, "same_ms_hit": 1,
            "prior_250ms_hit": 1, "last_attacker_only": 1, "unattributed": 2,
        }})

    def test_cutoff_and_logs_without_building_traces(self):
        event = "EE-AI 20 p1 cp building.lost unit=b_tower id=15 built=0 hp=5 last_owner=-1"
        hit = "EE-AI 14 p2 combat hit source=2 victim=15 owner=1 hp=3"
        self.assertEqual(territory_summary([hit, event], 1, 19), dict(player=1))
        self.assertEqual(territory_summary([hit], 1), dict(player=1))
        self.assertEqual(territory_summary([hit, event], 1, 20)["building_losses"]["b_tower"],
                         dict(lost=1, unfinished=1, prior_250ms_hit=1))

    def test_last_damage_in_same_tick_excludes_earlier_hits(self):
        result = territory_summary([
            "EE-AI 500 p1 cp building.lost unit=b_tower id=15 built=1 hp=3 last_owner=2",
            "EE-AI 500 p2 combat hit source=2 victim=15 owner=1 hp=3",
            "EE-AI 500 p2 combat hit source=3 victim=15 owner=1 hp=2",
        ], 1)
        self.assertEqual(result["building_losses"]["b_tower"],
                         dict(lost=1, unfinished=0, same_ms_hit=1, same_ms_hp_match=0))

    def test_only_pair_the_next_start_of_the_same_class(self):
        request = log("G.request class=t pos=7,8")
        start = log("G.start class=t site=4,4 range=5 labor=30,4,2")
        result = territory_summary([
            request, log("G.request class=t pos=5,5", seat=2), start,
            log("G.crew pos=7,8 guarded=0 gap=2,0"),
            log("G.crew pos=7,9 guarded=1 gap=0,0"),
            log("G.crew pos=1,1 guarded=1 gap=-1,-1"),
            start, request, log("G.start class=other site=1,1 range=5 labor=10,0,0"), start,
        ], 1)
        self.assertEqual(result["towers"], dict(starts=4, requests=2, paired=1, request_in_range=1,
                                               without_gatherers=1, gatherers_in_range=12, newly_covered_gatherers=6))
        self.assertEqual(result["crews"], dict(observations=3, protected_site=2, new_site=1, missing_route=1,
                                              protected_road=1, improved_road=1, new_road=1))

    def test_orphan_observations_are_rejected(self):
        with self.assertRaisesRegex(ValueError, "without a matching tower"):
            territory_summary([log("G.crew pos=7,8 guarded=0 gap=2,0")], 1)

    def test_repeated_holds_and_local_support(self):
        held = log("J.maintain b=40 type=wall guard=0,1,2 hold=1 dist=169 home=2,3,7,4")
        result = territory_summary([
            held, held, log("J.maintain b=42 type=tower guard=4,1,4 hold=0 dist=145 home=0,1,4,0"),
            log("J.maintain b=45 type=tower guard=1,2,3 hold=0 dist=225 home=0,0,4,0"),
            log("J.maintain b=42 type=tower guard=0,0,4 hold=0 dist=144 home=1,3,7,1"),
        ], 1)
        self.assertEqual(result["repairs"], dict(considered=5, held=2, held_by_type={"wall": 2},
                                                held_targets=1, long_overrun=3, long_overrun_covered=1))
        self.assertEqual(territory_summary([held], 2), dict(player=2))

    def test_deferred_sites_use_unique_ids_and_only_later_losses(self):
        def wait(building, foes, guard, ms=10, seat=1):
            return log(f"classic_lua repair.wait id={building} at=4,4 foes={foes} guard={guard} towers=0", ms, seat)

        def loss(building, ms):
            return f"EE-AI {ms} p1 cp building.lost unit=wall id={building} built=1 hp=1 last_owner=-1"

        events = [
            loss(17, 1), wait(16, 0, 0), wait(16, 4, 0), wait(17, 3, 2), wait(19, 8, 0, seat=2),
            loss(16, 12), wait(21, 1, 0, ms=16), loss(17, 20),
        ]
        result = territory_summary(events, 1, 15)
        self.assertEqual(result["repair_waits"], dict(attempts=3, exposed_trip=1, unguarded_site=1,
                                                     outnumbered_site=1, buildings=2, later_losses={"wall": 1}))
        self.assertNotIn("later_losses", territory_summary([wait(16, 5, 0)], 1)["repair_waits"])

    def test_site_selections_and_construction_are_different_events(self):
        choice = log("classic_lua tower.guard target=10 site=2,3 workers=4")
        start = "classic_lua build.start b_guard_tower_copper"
        events = [
            choice, log(start, seat=2), log(start), log(start),
            choice, log("classic_lua build.start b_farm"), log(start),
            log("classic_lua tower.guard target=11 site=4,5 workers=1"), log(start, ms=11),
        ]
        self.assertEqual(territory_summary(events, 1), dict(player=1, tower_sites=dict(selections=3, targets=2, starts=1)))
        self.assertEqual(territory_summary(events, 2), dict(player=2))

    def test_targeted_foundations_follow_hits_and_losses_by_id(self):
        choice = log("classic_lua tower.guard target=17 site=4,5 workers=6")
        start = log("classic_lua build.start b_guard_tower_copper")
        events = [
            choice, "EE-AI 10 p2 next next.cmd build b=9 result=ok",
            "EE-AI 10 p1 next next.cmd build b=42 result=ok", start,
            choice, "EE-AI 10 p1 next next.cmd build b=43 result=ok", start,
            "EE-AI 11 p1 combat hit source=42 victim=9 owner=2 hp=20",
            "EE-AI 12 p1 combat hit source=42 victim=8 owner=2 hp=15",
            "EE-AI 13 p2 combat hit source=9 victim=43 owner=1 hp=5",
            "EE-AI 14 p1 cp building.lost unit=b_guard_tower_copper id=43 built=0 hp=3 last_owner=2",
            "EE-AI 14 p2 combat hit source=9 victim=43 owner=1 hp=3",
            "EE-AI 20 p1 cp building.lost unit=b_guard_tower_bronze id=55 x=4 y=5 built=1 hp=0 last_owner=2",
        ]
        base = dict(start_ms=10, target=17, x=4, y=5, workers=6)
        self.assertEqual(territory_summary(events, 1)["guard_towers"], [
            dict(base, id=42, first_damage_ms=11, damage=35),
            dict(base, id=43, damage=0, first_hit_ms=13, lost_ms=14, built_at_loss=0),
        ])
        self.assertEqual(territory_summary(events, 1, 12)["guard_towers"][1], dict(base, id=43, damage=0))

    def test_unconfirmed_tower_has_no_damage_or_completion_evidence(self):
        choice = log("classic_lua tower.guard target=11 site=4,5 workers=1")
        start = log("classic_lua build.start b_guard_tower_copper")
        build = "EE-AI 10 p1 next next.cmd build b=6 result=ok"
        for events in ([choice, start], [choice, build, build, start],
                       [choice, build.replace("ok", "refused"), build, start],
                       [choice, build, log("classic_lua build.drop b_granary reason=no_builder"), start],
                       [choice, build, log("classic_lua build.resume b_farm"), start],
                       [choice, build, log("classic_lua build.start b_farm"), start]):
            self.assertNotIn("guard_towers", territory_summary(events, 1))

    def test_militia_probe_separates_the_road_from_the_site(self):
        result = territory_summary([
            log("G.response remote=0 towers=2 road=1"),
            log("G.response remote=0 towers=1 road=0"),
            log("G.response remote=1 towers=0 road=0"),
        ], 1)
        self.assertEqual(result["response"], dict(near=dict(calls=2, covered_site=2, covered_road=1),
                                                  remote=dict(calls=1, covered_site=0, covered_road=0)))


if __name__ == "__main__":
    unittest.main()
