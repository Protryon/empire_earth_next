"""Queue receipts are orders, not completed units or simultaneous queue depth."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import production_bursts as pb


def train(t, tech=3020, n=1, b=1, p=3, ids=(55,), result="ok"):
    return (f"EE-AI {t} p{p} next next.cmd train n={n} a={tech} b={b} "
            f"ids={pb.game_log.selection_hash(ids)} first={ids[0]} result={result} "
            "reason=none | f=18 w=175 s=15 g=2 i=2359")


class ProductionBursts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.catalog = pb.catalog()

    def test_two_different_charges_at_one_stable(self):
        lines = ["EE-GAME 4070399 p3 epoch to=3"]
        for i in range(8):
            t = 4503898 + 1026*i
            lines += [train(t, 4040), train(t)]
        lines.append(train(4600000))
        row, = pb.bursts(lines, self.catalog)
        self.assertEqual(set(row), set(pb.FIELDS))
        self.assertEqual((row["producer"], row["orders"], row["units"], row["total_units"]),
                         ("b_stable", 16, 16, 17))
        self.assertEqual((row["listed_food"], row["listed_gold"], row["listed_work_ms"]),
                         (1440, 1120, 728000))
        self.assertEqual((row["start_ms"], row["last_ms"], row["gold_left"]), (4503898, 4511080, "2"))
        self.assertEqual(row["composition"], "8*cav04_war_elephant/8*cav03_horseman")

    def test_first_peak_partially_funded_and_exact_boundary(self):
        lines = [train(1), train(10000, n=2, b=5), train(10001), train(20000, b=2)]
        row, = pb.bursts(lines, self.catalog)
        self.assertIsNone(row["epoch"])
        self.assertEqual((row["units"], row["orders"], row["total_units"], row["start_ms"]), (3, 2, 5, 1))

    def test_separate_players_epochs_and_buildings(self):
        lines = ["EE-GAME 0 p3 sample epoch=3 pop=90", train(3), train(3, p=1), train(3, ids=(56,)),
                 "EE-GAME 4 p3 epoch to=4", train(4), train(5)]
        rows = list(pb.bursts(lines, self.catalog, player=3, through_ms=4))
        self.assertEqual([(r["first"], r["epoch"], r["units"]) for r in rows],
                         [(55, 3, 1), (56, 3, 1), (55, 4, 1)])
        self.assertEqual(len(list(pb.bursts(lines, self.catalog))), 4)

    def test_no_charge_for_rejections_or_uncertain_building(self):
        lines = [train(10, n=0, result="refused"), train(20, ids=(55, 81)), "EE-AI 30 p3 next next.cmd train n=1 a=3020 b=1 result=ok"]
        self.assertEqual(list(pb.bursts(lines, self.catalog)), [])

    def test_invalid_training_data(self):
        for lines in ([train(5, n=0)], [train(5, tech=999999)], [train(5), train(2)]):
            with self.assertRaises(ValueError):
                list(pb.bursts(lines, self.catalog))
