"""Check the two seats, the shared horizon and the cost of funding a defender."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import relief_orders as relief

CATALOG = {1: {"mUnitClass": "pike", "parents[0]": "b_barracks"},
           2: {"mUnitClass": "citizen", "parents[0]": "b_capitol"}}
PRICES = {"pike": 90, "rider": 200, "citizen": 50}
PAID = "EE-AI 10 p1 next next.cmd train a=1 n=1 result=ok"
DECISION = "EE-AI 10 p1 next next.print classic_lua relief.train class=pike slow=defeat cost=40"


def measure(*lines):
    return list(relief.windows(lines, 1, 10, 120011, catalog=CATALOG, prices=PRICES))


class ReliefOrders(unittest.TestCase):
    def test_charge_each_paid_unit_once(self):
        first, last = measure(PAID.replace("n=1", "n=2"), DECISION, DECISION.replace("defeat", "gold"),
                              "EE-AI 120011 p1 next next.cmd train a=2 n=1 result=ok",
                              "EE-AI 120012 p1 next next.cmd train a=2 n=2 result=ok")
        self.assertEqual((2, "end"), (first["minutes"], last["minutes"]))
        self.assertEqual((2, 180, 2, 1, 80), tuple(first[k] for k in
                         ("paid", "listed", "override", "urgent", "earmark")))
        self.assertEqual((0, 1), (first["hires"], last["hires"]))

    def test_need_an_unused_receipt_for_that_class_seat_and_tick(self):
        for payment in (PAID.replace("ok", "failed"), PAID.replace("p1", "p2"),
                        PAID.replace("a=1", "a=2"), PAID.replace("10", "9"), PAID.replace("10", "11")):
            with self.assertRaises(ValueError):
                measure(payment, DECISION)
        with self.assertRaises(ValueError):
            measure(PAID, DECISION, DECISION)
        with self.assertRaises(ValueError):
            measure(PAID.replace("n=1", "n=0"))

    def test_replacement_costs_and_completed_buildings(self):
        early, end = measure("EE-AI 10 p2 next next.death unit=rider killer=1:pike",
                             "EE-GAME 10 p1 cp unit.death unit=pike killer=2:rider",
                             "EE-GAME 120010 p1 cp building.lost unit=b_barracks built=1 last_owner=2",
                             "EE-GAME 120010 p1 cp building.lost unit=b_stable built=0 last_owner=2",
                             "EE-GAME 120010 p1 cp building.lost unit=b_stable built=1 last_owner=1")
        self.assertEqual((1, 1, 110), (early["dead"], early["enemy_dead"], early["exchange"]))
        self.assertEqual((1, 1, 1), (end["lost"], end["yards"], end["barracks"]))

    def test_delete_and_off_map_keep_last_killer(self):
        ids = relief.game_log.selection_hash([4])
        loss = "EE-AI 10 p1 next next.death unit=citizen killer=2:rider "
        _, last = measure(loss + "id=3 x=2 y=14", loss + "id=4",
                          f"EE-AI 10 p1 next next.cmd delete n=1 result=ok first=4 ids={ids}",
                          loss + "id=5 x=-10000 y=-10000 age=3",
                          loss.replace("citizen", "female_citizen") + "id=6",
                          loss.replace("2:rider", "1:rider") + "id=7")
        self.assertEqual(2, last["citizens"])
        self.assertEqual(0, last["military"])


if __name__ == "__main__":
    unittest.main()
