"""Keep comparisons aligned when several defensive orders change at different times."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_decisions as d


class Response(unittest.TestCase):
    a = dict(seed="1981", seat="1", offset="0", order_ms="", policy="fieldLine", sample_ms="3500")
    hit = "attack n=2 a=7 first=9 result=ok"
    delay = "move n=3 a=9 first=9 result=ok"
    later = "attack n=1 a=11 first=5 result=ok"
    ref = [
        "EE-AI 1000 p1 next next.cmd " + hit + " | f=2",
        "EE-AI 1000 p1 next next.print classic_lua siege.respond target=7 type=gun_siege04_catapult sent=2 cavalry=0",
        "EE-AI 1030 p2 combat hit source=7 victim=21 owner=1 hp=120",
        "EE-AI 2000 p1 next next.cmd " + later + " | f=2",
    ]
    early = a | dict(policy="lineForce", order_ms="1000", original=hit, changed=delay)
    other = a | dict(policy="lineShot", order_ms="2000", original=later, changed=delay)

    def test_reinforcing_one_fighter_is_not_a_one_unit_selection(self):
        single = dict(accepted=1, selected=1, continuing=0, first=55, target=27, ms=2000)
        orders = [single, single, single | dict(first=56, selected=2, continuing=1),
                  single | dict(first=57, selected=2, continuing=0), single | dict(accepted=2, selected=2)]
        self.assertEqual(d.dispatches(orders), dict(responses=5, single=4, unique_single=3, selected_one=2,
                                                    unique_selected_one=1, joining=1))

    def logs(self, roots, key, item):
        if item["policy"] == "lineForce":
            return [self.ref[0].replace(self.hit, self.delay), self.ref[2]]
        if item["policy"] == "lineShot":
            return self.ref[:3] + [self.ref[-1].replace(self.later, self.delay)]
        return self.ref

    def test_keep_the_earliest_target_and_shortest_paired_end(self):
        late = [self.a | dict(sample_ms="2100"), self.other | dict(sample_ms="2100")]
        with patch.object(d.paired, "draw_lines", self.logs):
            rows = list(d.compare(None, [late, [self.a, self.early]], [5], align=True))
        self.assertEqual(len(rows), 4)
        self.assertEqual([r["single"] for r in rows], [0]*4)
        self.assertEqual([r["sent"] for r in rows], [2, 0, 2, 2])
        for r in rows:
            self.assertEqual((r["target"], r["unit"]), (7, "gun_siege04_catapult"))
            self.assertEqual((r["start_ms"], r["observed_ms"], r["incoming_damage"]), (1000, 1101, 120))

    def test_target_is_a_siege_unit_even_when_it_is_not_a_catapult(self):
        ref = [s.replace("gun_siege04_catapult", "inf02_sampson") for s in self.ref]
        self.assertEqual(d.clock([ref, self.logs(None, None, self.early)], 1, 1000, self.early),
                         (7, "inf02_sampson"))

    def test_refuse_unrelated_earlier_attack_or_changed_target(self):
        with self.assertRaises(ValueError):
            d.clock([self.ref, self.logs(None, None, self.other)], 1, 2000, self.other)
        trial = self.logs(None, None, self.early)
        for records in (self.ref[1:], [s.replace("target=7", "target=8") for s in self.ref]):
            with self.assertRaises(ValueError):
                d.clock([records, trial], 1, 1000, self.early)

    def test_follow_the_reference_soldier_even_after_reassignment(self):
        with self.assertRaises(ValueError):
            d.solo_order(self.ref, 1, 1000, 7)
        lines = [self.ref[0].replace("n=2", "n=1"), self.ref[1].replace("sent=2", "sent=1")]
        self.assertEqual(d.solo_order(lines, 1, 1000, 7), 9)
        with self.assertRaises(ValueError):
            d.solo_order(lines, 1, 1000, 11)
        history = [
            "EE-AI 999 p1 combat hit source=9 victim=7 owner=2 hp=5",
            "EE-AI 1000 p1 combat hit source=9 victim=7 owner=2 hp=2",
            "EE-AI 1001 p1 combat hit source=9 victim=11 owner=2 hp=4",
            "EE-AI 1002 p2 combat hit source=11 victim=9 owner=1 hp=3",
            "EE-AI 1005 p2 combat hit source=7 victim=9 owner=1 hp=8",
            "EE-AI 1005 p2 combat hit source=7 victim=8 owner=1 hp=20",
            "EE-AI 1010 p2 combat hit source=7 victim=9 owner=1 hp=7",
            "EE-AI 1010 p1 cp unit.death unit=inf02_spearman id=9",
        ]
        row = d.contact(history, 1, 1000, 1010, 7, 9)
        self.assertEqual(row, dict(fighter=9, fighter_death_ms=None, fighter_attackers=2, fighter_damage=6,
                                   fighter_to_gun=2, fighter_received=11, gun_hits_fighter=1, gun_to_fighter=8,
                                   sources=1, sources_10s=1, finisher=None, finisher_type=None))
        self.assertEqual(d.contact(history, 1, 1000, 1011, 7, 9),
                         row | dict(fighter_death_ms=10, fighter_received=18, gun_hits_fighter=2, gun_to_fighter=15))
        with self.assertRaises(ValueError):
            d.contact(history+history[-1:], 1, 1000, 1011, 7, 9)

    def test_finisher_requires_a_hit_from_the_named_source_in_the_death_tick(self):
        lines = [f"EE-AI {t} p1 combat hit source={uid} victim=7 owner=2 hp={damage}"
                 for t, uid, damage in [(1, 4, 7), (9998, 8, 2), (9999, 8, 4),
                                        (10000, 2, 0), (10001, 9, 8)]]
        killed = "EE-AI 10001 p2 cp unit.death unit=gun_siege04_catapult id=7 last=9 killer=1:inf04_phalanx:s"
        outcome = d.contact(lines + [killed], 1, 0, 10002, 7, 4)
        self.assertEqual((outcome["sources"], outcome["sources_10s"]), (3, 2))
        self.assertEqual((outcome["finisher"], outcome["finisher_type"]), (9, "inf04_phalanx"))
        for other in (killed.replace("last=9", "last=8"), killed.replace("10001", "10002"),
                      killed.replace("killer=1:", "killer=2:")):
            self.assertIsNone(d.contact(lines + [other], 1, 0, 10003, 7, 4)["finisher"])

    def test_no_choosing_between_draw_points(self):
        repeated = [item | dict(count="1", draws="64", order_ms="1000") for item in (self.a, self.early)]
        with self.assertRaises(ValueError):
            list(d.compare(None, [repeated], align=True))
        with self.assertRaises(ValueError):
            list(d.compare(None, [repeated, repeated]))


if __name__ == "__main__":
    unittest.main()
