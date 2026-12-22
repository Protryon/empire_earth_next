import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import emergency_orders as orders
import granary_pairs


class EmergencyOrders(unittest.TestCase):
    view = "EE-AI 10 p1 next next.view army=0/0"
    order = "EE-AI 50 p1 next next.cmd train n=1 a=5402 b=1 first=1 result=ok"
    bought = "EE-AI 50 p1 next next.print classic_lua reserve.guard class=bow n=2 army=2 threat=56"
    blocked = "EE-AI 25 p1 next next.print classic_lua reserve.defense class=bow req=2 free=1 army=0"

    def count(self, *events):
        return orders.count([self.view, *events], 1, 60, {"5402": "bow"})

    def test_steps_receipts_and_cutoff(self):
        r = self.count(self.blocked, self.blocked.replace("bow", "horse"),
                       self.blocked.replace("25", "35").replace("army=0", "army=3"),
                       self.view.replace("p1", "p2"), self.view.replace("10", "70"),
                       self.order, self.bought, self.bought.replace("50", "90"))
        self.assertEqual((r["blocked_steps"], r["blocked_empty"], r["views"], r["no_land_army"]), (2, 1, 1, 1))
        self.assertEqual((r["first_guard"], r["guards"], r["trained"]), (50, 1, "bow"))

    def test_wrong_or_reused_order(self):
        for receipt in ("", self.order.replace("ok", "failed"), self.order.replace("b=1", "b=4"),
                        self.order.replace("50 ", "49 "), self.order.replace("5402", "1234")):
            with self.assertRaisesRegex(ValueError, "emergency training"):
                self.count(receipt, self.bought)
        with self.assertRaisesRegex(ValueError, "emergency training"):
            self.count(self.order, self.bought, self.order, self.bought)
        with self.assertRaisesRegex(ValueError, "producer"):
            self.count(self.blocked.replace("free=1", "free=0"))

    def test_replenishment_can_replace_losses(self):
        line = self.bought.replace("guard", "line").replace("n=2", "n=12").replace("army=2", "army=7")
        self.assertEqual(self.count(self.order, line)["trained"], "bow")
        for wrong in (line.replace("army=7", "army=8"), line.replace("n=12", "n=0"),
                      line.replace("line", "guard").replace("army=7", "army=2")):
            with self.assertRaisesRegex(ValueError, "emergency training"):
                self.count(self.order, wrong)
        with self.assertRaisesRegex(ValueError, "emergency training"):
            self.count(line)

    def test_full_change_attribution(self):
        granary_pairs.check_change(None, "", 12)
        granary_pairs.check_change(50, "50", 12)
        granary_pairs.check_change(50, "1049", 12)
        for first, tick in [(None, "50"), (50, ""), (50, "49"), (50, "1050")]:
            with self.assertRaisesRegex(ValueError, "disagree"):
                granary_pairs.check_change(first, tick, 12)

    def test_same_seat_same_cutoff_and_empty_defense(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            scores, old, new = root / "scores.csv", root / "old", root / "new"
            first = self.bought.replace("n=2", "n=1")
            for p in old, new:
                (p / "12").mkdir(parents=True)
            (old / "12/game.log").write_text(self.view)
            log = new / "12/game.log"
            log.write_text("\n".join((self.view, self.order, first)))
            header = ("seed,seat,policy,last_sample_ms,first_changed_tick_ms,"
                      "deposited,lost_land,land_off_map,land_combat_deaths\n")
            scores.write_text(header + "12,1,control,60,55,0,0,0,0\n12,1,homeguard,60,55,0,0,0,0\n")
            args = [(scores, old, new)], {"5402": "bow"}
            with self.assertRaisesRegex(ValueError, "last soldier"):
                list(orders.full_games(*args, start_empty=True))
            log.write_text(log.read_text().replace("army=2", "army=0"))
            a, b = orders.full_games(*args, start_empty=True)
            self.assertEqual((a["guards"], b["guards"], b["pair"]), (0, 1, "homeguard"))
            scores.write_text(scores.read_text().replace("control,60", "control,59"))
            with self.assertRaisesRegex(ValueError, "invalid score pair"):
                list(orders.full_games(*args))


if __name__ == "__main__":
    unittest.main()
