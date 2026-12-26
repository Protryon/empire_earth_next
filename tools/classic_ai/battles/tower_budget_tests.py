"""Check matched ground, unit identities and equal-price relief for small attack groups."""
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_budget as budget


class Relief(unittest.TestCase):
    def test_supported_groups_on_identical_ground(self):
        cases = list(budget.cases())
        self.assertEqual(len(cases), 960)
        for i in range(0, len(cases), 5):
            before, *others = cases[i:i+5]
            self.assertEqual([b.label.split("_")[1] for b in cases[i:i+5]], list(budget.ARMS))
            original = int(before.label.removeprefix("column").split("_")[0])
            self.assertEqual(before.attack, budget.ROSTERS[original])
            for case in others:
                self.assertEqual((case.seed, case.seat, case.epoch, case.width, case.gap, case.defense, case.footprint),
                                 (before.seed, before.seat, before.epoch, before.width, before.gap,
                                  before.defense, before.footprint))
                self.assertEqual(case.attack[:len(before.attack)], before.attack)
                self.assertEqual(budget.s.cost(case.attack)-budget.s.cost(before.attack), 300)
                self.assertTrue(set((x, y) for _, _, x, y in case.slots()) <= set(case.footprint))

    def test_both_sides_for_each_arm_and_guard(self):
        from collections import Counter
        counts = Counter((b.label, b.seat, b.defense.count(b.defense[0]),
                          len(b.defense)-b.defense.count(b.defense[0])-1) for b in budget.cases())
        self.assertEqual(len(counts), 8*5*2*2*3)
        self.assertEqual(set(counts.values()), {2})

    def test_second_purchase_keeps_the_first_options_and_uses_the_same_guards(self):
        short, long = list(budget.cases()), list(budget.cases(extended=True))
        self.assertEqual(len(long), 1344)
        for j, i in enumerate(range(0, len(short), 5)):
            before = short[i]
            batch = long[j*7:j*7+7]
            self.assertEqual([b.label.split("_")[1] for b in batch], list(budget.EXTENDED))
            self.assertEqual([b.attack for b in batch[:2]], [b.attack for b in short[i+3:i+5]])
            for price, case in zip([300, 300]+[600]*5, batch, strict=True):
                self.assertEqual((case.seed, case.seat, case.gap, case.width, case.epoch, case.defense),
                                 (before.seed, before.seat, before.gap, before.width, before.epoch, before.defense))
                self.assertEqual(budget.s.cost(case.attack)-budget.s.cost(before.attack), price)
                self.assertEqual(case.footprint, batch[0].footprint)
                self.assertTrue(set((x, y) for _, _, x, y in case.slots()) <= set(case.footprint))
            ram, gun = [b.attack[len(before.attack):] for b in batch[:2]]
            self.assertEqual([b.attack[len(before.attack):] for b in batch[2:5]], [ram*2, ram+gun, gun*2])
            self.assertEqual([b.attack for b in batch[5:]], [b.attack+gun for b in short[i+1:i+3]])

    def test_refuse_a_partial_bank(self):
        with tempfile.TemporaryDirectory() as td:
            p = Path(td)
            (p/"setup.json").write_text(json.dumps({"seconds": 195}))
            (p/"cases.json").write_text(json.dumps([next(budget.cases()).record()]))
            with self.assertRaisesRegex(ValueError, "complete matched"):
                list(budget.verify(p))

    def test_opening_keeps_every_early_order_and_the_exact_site(self):
        def trace(no, x, t, order):
            with tempfile.TemporaryDirectory() as td:
                f = Path(td)/"trace"
                f.write_text(f"debugstring EE-AI 5 p1 next next.script name=match{no}\n"
                             f"debugstring EE-AI 6 p1 next next.print battle.site x={x} token={no:016x}\n"
                             f"debugstring EE-AI {t} p1 next next.cmd {order}\n"
                             f"debugstring EE-AI 195000 p1 next next.cmd extra={no}\n")
                return list(budget.opening(f))
        left = trace(0, 37, 194999, "move")
        self.assertEqual(len(left), 3)
        self.assertEqual(left, trace(15, 37, 194999, "move"))
        self.assertNotEqual(left, trace(15, 36, 194999, "move"))
        self.assertNotEqual(left, trace(15, 37, 194998, "move"))
        self.assertNotEqual(left, trace(15, 37, 194999, "stop"))


if __name__ == "__main__":
    unittest.main()
