"""Check paid Stone orders and subsequent gold receipts, independent of desired orders."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_gold as gold


def event(ms, body, balance=683):
    return f"EE-AI {ms} p1 {body} | f=1634 w=1499 s=115 g={balance} i=873"


def buy(ms, unit, balance):
    return event(ms, f"next next.cmd train n=1 a={unit} b=1 ids=ab first=7 result=ok reason=none", balance)


GATE = event(1, "next next.print classic_lua reserve.slots kind=gold class=prophet n=3 free=1 "
                "stock=683 price=200 need=161")
HOLD = event(1, "next next.print classic_lua reserve.shelter gap=161 gold=75 until=90001 army=16 item=prophet")


class Gold(unittest.TestCase):
    def test_selection(self):
        for probe in [GATE, HOLD, GATE.replace("kind=gold", "kind=iron")]:
            self.assertEqual(gold.gates([probe], 1), [(1, "prophet", 683, 161)])
            self.assertEqual(gold.gates([probe], 2), [])
        for bad in [GATE.replace("kind=gold", "kind=wood"),
                    GATE.replace("free=1", "free=3"), GATE.replace("price=200", "price=0"),
                    HOLD.replace("90001", "90002"), HOLD.replace("90001", "1")]:
            with self.assertRaises(ValueError):
                gold.gates([bad], 1)

    def test_balance_after_only_paid_orders(self):
        records = [GATE, buy(1, 1077, 483), buy(1, 2009, 453), buy(1, 2024, 453),
                   buy(1, 2009, 453).replace("=ok", "=refused").replace("n=1", "n=0"),
                   buy(1, 2001, 453), buy(1, 1074, 453),
                   buy(3, 1077, 253), buy(3, 2009, 223), buy(4, 2009, 193),
                   event(5, "- deposit unit=4 cls=480 res=5 carried=15 amount=15"),
                   event(6, "next next.death unit=citizen x=5 doing=gold now=move"),
                   event(7, "- deposit unit=5 cls=480 res=5 carried=15 amount=15")]
        report = gold.transactions(records, 1, 1, 7)
        self.assertEqual([report[n] for n in [*gold.UNITS.values(), "other_orders"]], [1]*5)
        self.assertEqual((report["after_gold"], report["next_ms"], report["gold_after_next"]), (453, 3, 223))
        self.assertEqual((report["next_prophets"], report["next_slingers"]), (1, 1))
        self.assertEqual((report["new_gold_ms"], report["gold_after"], report["doing_gold_deaths"]), (5, 15, 1))

    def test_empty_update_and_missing_evidence(self):
        self.assertEqual(gold.transactions([HOLD], 1, 1, 2)["after_gold"], 683)
        for bad in [[], [buy(1, 1077, 81).replace("n=1", "n=2")], [buy(1, 2009, 50).split(" |")[0]],
                    [event(1, "next next.cmd train unknown")], [HOLD, event(1, "- deposit unit=5")]]:
            with self.assertRaises(ValueError):
                gold.transactions(bad, 1, 1, 2)


if __name__ == "__main__":
    unittest.main()
