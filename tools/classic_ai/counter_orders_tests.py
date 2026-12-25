"""Compare old and current counterattack traces on the same one-unit receipt."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import counter_orders as c

ATTACK = "EE-AI 300 p2 next next.cmd attack n=1 a=21 b=0 first=14 result=ok"
START = "EE-AI 300 p2 next next.print classic_lua siege.respond target=21 type=gun_siege04_catapult "
OLD = START + "sent=2 cavalry=2"
NEW = START + "sent=1 cavalry=2 selected=2 continuing=1 eligible=4"


class Receipts(unittest.TestCase):
    def test_exact_simulation_and_other_lines(self):
        with TemporaryDirectory() as old, TemporaryDirectory() as new:
            a, b = Path(old), Path(new)
            for root, line in ((a, OLD), (b, NEW)):
                (root/"game.log").write_text(ATTACK + "\n" + line + " | f=10\n")
                (root/"ticks").write_bytes(b"abc")
            self.assertEqual(c.verify_trace(a, b, 2)["accepted"], 1)
            with self.assertRaises(ValueError):
                c.verify_trace(a, b, 1)
            (b/"game.log").write_text(ATTACK + "\n" + NEW + " | f=12\n")
            with self.assertRaises(ValueError):
                c.verify_trace(a, b, 2)
            (b/"ticks").write_bytes(b"abd")
            with self.assertRaisesRegex(ValueError, "ticks"):
                c.verify_trace(a, b, 2)

    def test_repeated_orders_and_old_syntax(self):
        lines = [ATTACK, OLD, "debugstring "+ATTACK.replace("300", "400"), NEW.replace("300", "400")]
        a, b = list(c.orders(lines, 2))
        self.assertEqual((a["selected"], a["accepted"], a["continuing"]), (2,1,None))
        self.assertEqual((b["selected"], b["accepted"], b["continuing"]), (2,1,1))
        self.assertEqual(c.counts([a,b]), dict(responses=2,targets=1,selected=4,selected_one=0,accepted=2,
                                             single=2,unique_single=1,first_ms=300,first_order=1))
        self.assertEqual(list(c.orders(lines, 1)), [])

    def test_match_only_admitted_orders(self):
        for bad in (ATTACK.replace("ok","blocked"), ATTACK.replace("a=21","a=12"),
                    ATTACK.replace("300","299"), ATTACK.replace("attack","move"), ATTACK.replace("p2","p1")):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(c.orders([bad, NEW], 2))
        for notice in (NEW.replace("1 cavalry","2 cavalry"), NEW.replace("eligible=4","eligible=1"),
                       NEW.replace("continuing=1","continuing=2"), NEW.replace("selected=2",""),
                       OLD.replace("cavalry=2","cavalry=3")):
            with self.subTest(notice=notice), self.assertRaises(ValueError):
                list(c.orders([ATTACK, notice], 2))
        with self.assertRaises(ValueError):
            list(c.orders([ATTACK, NEW, NEW], 2))


if __name__ == "__main__":
    unittest.main()
