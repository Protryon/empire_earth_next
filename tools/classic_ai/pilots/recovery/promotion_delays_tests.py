"""Check dispatch receipts and follow the same citizens after a stall."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import promotion_delays as trips


class Promotions(unittest.TestCase):
    offer = "EE-AI 110 p1 next next.print classic_lua promote.offer id=34 room=3 n=2 first=16777377"
    group = "EE-AI 110 p1 next next.members garrison ids=c487eba6 units=16777377,16777710"
    receipt = "EE-AI 110 p1 next next.cmd garrison n=2 a=34 ids=c487eba6 first=16777377 result=ok"
    single = "EE-AI 112 p1 next next.cmd garrison n=1 a=34 first=7 result=ok"
    pause = "EE-AI 210 p1 next next.print classic_lua promote.wait id=34 room=3 orders=22 first=110"

    def test_nearby_dispatch(self):
        self.assertTrue(trips.near({"from": "10,14", "pos": "4,6"}))
        self.assertFalse(trips.near({"from": "11,14", "pos": "4,6"}))
        with self.assertRaises(ValueError):
            trips.near({"from": "14", "pos": "4,6"})

    def test_receipt(self):
        records = [self.offer, self.group, self.receipt, self.single, self.single.replace("ok", "rejected"),
                   self.pause, self.pause.replace("p1", "p2"), self.pause.replace("210", "211")]
        sent, waits = trips.orders(records, 1, 210)
        self.assertEqual([r.ids for r in sent], [(16777377, 16777710), (7,)])
        self.assertEqual(waits, [(210, 34, 3, 110, 22)])
        for batch in ([self.offer, self.single], [self.offer], [self.group],
                      [self.receipt], [self.offer, self.group, self.receipt.replace("34", "35")],
                      [self.group.replace("16777710", "16777711"), self.receipt],
                      [self.offer.replace("n=2", "n=3"), self.group, self.receipt]):
            with self.subTest(batch=batch), self.assertRaises(ValueError):
                trips.orders(batch, 1, 210)

    def test_same_workers_and_latest_site(self):
        order = trips.Order
        sent = [order(90, 34, (6,), None), order(99, 99, (6,), None), order(100, 34, (8, 9), None),
                order(110, 34, (10,), None), order(200, 99, (8,), None)]
        off = "EE-AI 115 p1 next next.death unit=citizen id=8 x=-10000 y=-10000 killer=2:enemy:s"
        load = "EE-AI 114 p1 - deposit unit=6 amount=10 store=34"
        lines = [load, load.replace("unit=6", "unit=13"), load.replace("store=34", "store=3"),
                 off, off.replace("id=8", "id=6"), off.replace("id=8", "id=9").replace("-10000", "5"),
                 off.replace("id=8", "id=10").replace("115", "121000"), load.replace("114", "700000")]
        r = trips.crew_result(lines, 1, 750000, sent, 100, 34, {6, 8, 9, 10})
        self.assertEqual(r, dict(orders=2, assigned=3, linked=1, store=30, deposited=20, off_map=3, killed=1))


if __name__ == "__main__":
    unittest.main()
