"""Defender composition and the second purchase are the only decisions within a site."""
from collections import Counter
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_guards as guards


class CounterPurchase(unittest.TestCase):
    def test_prices_and_combinations(self):
        cases = list(guards.cases())
        self.assertEqual(len(cases), 1024)
        schedule = Counter()
        for i in range(0, len(cases), 16):
            block = cases[i:i+16]
            self.assertEqual(len({(b.seed, b.gap, b.width, b.seat, b.epoch, b.footprint) for b in block}), 1)
            for b in block:
                original, defenders, arm = b.label.split("_")
                team = guards.relief.ROSTERS[int(original.removeprefix("guard"))]
                defense = [name for name in b.defense if name not in guards.s.BUILDINGS]
                self.assertEqual(len(set(defense)), 1)
                self.assertEqual(guards.s.cost(defense), 840)
                self.assertEqual(b.attack[:len(team)], team)
                self.assertEqual(guards.s.cost(b.attack[len(team):]), 600)
                self.assertEqual(sum(name in guards.s.GUNS for name in b.attack), 2 if arm == "guns" else 1)
                self.assertTrue({(x, y) for _, _, x, y in b.slots()} <= set(b.footprint))
                towers = sum(t in guards.s.TOWERS for t in b.defense)
                schedule[original, b.seed, b.seat, towers, defenders, arm] += 1
            self.assertEqual({tuple(b.label.split("_")[1:]) for b in block},
                             {(d, a) for d in guards.DEFENSES for a in guards.ORDERS})
        self.assertEqual(len(schedule), len(cases))
        self.assertEqual(set(schedule.values()), {1})

    def test_blended_guards(self):
        cases = list(guards.cases(True))
        self.assertEqual(len(cases), 768)
        self.assertFalse({b.seed for b in cases} & {b.seed for b in guards.cases()})
        for i in range(0, len(cases), 12):
            group = cases[i:i+12]
            self.assertEqual(len({b.footprint for b in group}), 1)
            self.assertEqual(len({b.defense for b in group}), 6)
            for a, b in zip(group[::2], group[1::2], strict=True):
                self.assertEqual(a.defense, b.defense)
                self.assertEqual(a.attack[:-6], b.attack[:-6])
                self.assertEqual(a.attack[-1], b.attack[-1])
                self.assertNotEqual(a.attack[-6], b.attack[-6])
                self.assertEqual(guards.s.cost(a.attack[-6:]), 600)
                self.assertEqual(guards.s.cost(b.attack[-6:]), 600)
                mobile = [u for u in a.defense if u not in guards.s.BUILDINGS]
                self.assertGreater(len(set(mobile)), 1)
                self.assertEqual(guards.s.cost(mobile), 840)

    def test_prediction_does_not_need_a_report(self):
        cases = list(guards.cases())
        estimates = list(guards.choices(cases, 4))
        self.assertEqual(len(estimates), len(cases))
        for i in range(0, len(cases), 4):
            scores, picks = zip(*estimates[i:i+4])
            self.assertEqual(sum(picks), 1)
            self.assertEqual(scores[picks.index(1)], max(scores))
        self.assertEqual([b.label.split("_")[-1] for b, (_, pick) in
                         zip(cases[:16], estimates[:16], strict=True) if pick],
                         ["pikesGun"]*3+["swordsGun"])
        self.assertEqual(list(guards.choices(cases[:1]*2, 2))[1][1], 0)
        with self.assertRaisesRegex(ValueError, "missing escort"):
            list(guards.choices(cases[:3], 2))

    def test_reject_a_partial_schedule(self):
        with tempfile.TemporaryDirectory() as td:
            source = Path(td)
            (source/"setup.json").write_text(json.dumps({"seconds": 420}))
            (source/"cases.json").write_text(json.dumps([next(guards.cases()).record()]))
            with self.assertRaisesRegex(ValueError, "matched guard"):
                list(guards.verify(source))


if __name__ == "__main__":
    unittest.main()
