"""Keep garrison orders distinct from combat deaths and ordinary deposit bonuses."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capitol_orders as orders


class Orders(unittest.TestCase):
    choose = ("EE-AI 30 p1 next next.print classic_lua capital.select original=124 crew=6 active=3 options=8 "
              "best=99 best_crew=11 use=99 threat=0 land=122")
    fill = "EE-AI 30 p1 next next.print classic_lua capital.fill id=99 x=32 y=20 room=10 sent=2"
    members = "EE-AI 30 p1 next next.members garrison ids=638cdf32 units=11,12"
    receipt = "EE-AI 30 p1 next next.cmd garrison n=2 a=99 b=0 ids=638cdf32 first=11 result=ok"
    sent = [fill, members, receipt]
    denied = "EE-AI 30 p1 next next.garrison_fill id=99 n=8 done=0"
    off = "EE-AI 35 p1 next next.death unit=citizen x=-10000 y=-10000 id=11 killer=2:spear:s"
    kill = "EE-AI 35 p1 next next.death unit=citizen x=32 y=18 id=12 killer=2:spear:s"
    deposit = "EE-AI 40 p1 - deposit unit=10 res=5 carried=10 amount=15 bonus=0.500 store=110"
    train = "EE-AI 40 p1 next next.cmd train n=1 a=1074 b=1 first=110 result=ok"

    def test_received_orders(self):
        data = orders.audit([self.choose, *self.sent, self.denied, *self.sent, self.off, self.kill,
                             self.deposit, self.train, self.train.replace("train", "cancel")], 1, 40)
        self.assertEqual((data["ordered"], data["repeat_ms"], data["workers_sent"]), (4, 2, 2))
        self.assertEqual((data["off_map"], data["linked_off"], data["linked_combat"]), (1, 1, 1))
        self.assertEqual((data["denied"], data["grants"]), (1, 0))
        self.assertEqual((data["all_orders"], data["same_destination"], data["changed_destination"]), (4, 2, 0))
        self.assertEqual((data["hires"], data["canceled"]), (1, 1))

    def test_different_orders(self):
        changed = "EE-AI 33 p1 next next.cmd garrison n=1 a=98 first=11 result=ok"
        data = orders.audit([self.choose, *self.sent, changed.replace("33 ", "30 "), self.deposit], 1, 40)
        self.assertEqual((data["same_destination"], data["changed_destination"]), (0, 1))
        expired = self.off.replace("35 p1", "120031 p1")
        for extra in ([changed, self.off], [expired]):
            data = orders.audit([self.choose, *self.sent, *extra,
                                 self.deposit.replace("40 p1", "150000 p1")], 1, 150000)
            self.assertEqual(data["off_map"], 1)
            self.assertEqual(data["linked_off"], 0)
        denied = self.receipt.replace("result=ok", "result=denied")
        data = orders.audit([self.choose, self.fill, denied, self.off, self.deposit], 1, 40)
        self.assertEqual((data["rejected"], data["workers_sent"], data["linked_off"]), (1, 0, 0))

    def test_metal_selection(self):
        data = orders.audit([self.choose.replace("use=99", "use=0"), self.deposit, self.deposit.replace("res=5", "res=6"),
                             self.deposit.replace("res=5", "res=4"), self.deposit.replace("p1", "p2"),
                             self.deposit.replace("0.500", "0.250"), self.deposit.replace("40 ", "41 ")], 1, 40)
        self.assertEqual((data["deposits"], data["metal_loads"], data["half_loads"]), (4, 3, 2))
        self.assertEqual((data["half_credited"], data["carried"]), (30, 30))

    def test_live_orders_begin_at_bronze(self):
        events = [self.members, self.receipt, self.members, self.receipt, self.denied, self.deposit]
        data = orders.audit(events, 1, 40, bronze=30)
        self.assertEqual((data["all_orders"], data["same_destination"], data["denied"]), (4, 2, 1))
        late = orders.audit(events, 1, 40, bronze=31)
        self.assertEqual((late["all_orders"], late["credited"]), (0, 15))
        absent = orders.audit(events, 1, 40, bronze=41)
        self.assertEqual((absent["all_orders"], absent["credited"]), (0, 0))
        with self.assertRaisesRegex(ValueError, "missing deposits"):
            orders.audit(events[:-1], 1, 40, bronze=41)

    def test_local_towns_use_the_local_player_numbers(self):
        trips = "EE-AI 10 p1 cp trips settlements=2 towncenters=1 granaries=1"
        events = [trips, trips.replace("=1 ", "=3 "), trips.replace("p1", "p2"), self.deposit,
                  self.deposit.replace("p1", "p2"), "debugstring " + self.deposit.replace("p1", "p2")]
        count = orders.pilot_metrics.inspect(events, 1, 10, 40, {}, True, local=True)
        self.assertEqual((count["towns_first"], count["towns_last"], count["towns_added"]), (1, 3, 2))
        self.assertEqual(count["gold_credited"], 15)
        count = orders.pilot_metrics.inspect(events, 2, 10, 40, {}, True)
        self.assertEqual((count["gold_credited"], count["towns_last"]), (15, 0))

    def test_unmatched(self):
        for bad in ([self.fill], [self.fill, self.members], [self.choose],
                    [self.fill, self.members, self.receipt.replace("n=2", "n=1")],
                    [self.fill.replace("id=99", "id=55")], [self.fill, self.receipt],
                    [self.deposit.replace("40 ", "29 ")]):
            with self.assertRaises(ValueError):
                orders.audit([self.choose, *bad, self.deposit], 1, 40)


if __name__ == "__main__":
    unittest.main()
