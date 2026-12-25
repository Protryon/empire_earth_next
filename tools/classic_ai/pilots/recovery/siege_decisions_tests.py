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

    def test_no_choosing_between_draw_points(self):
        repeated = [item | dict(count="1", draws="64", order_ms="1000") for item in (self.a, self.early)]
        with self.assertRaises(ValueError):
            list(d.compare(None, [repeated], align=True))
        with self.assertRaises(ValueError):
            list(d.compare(None, [repeated, repeated]))


if __name__ == "__main__":
    unittest.main()
