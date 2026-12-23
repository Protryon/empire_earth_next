"""Tests for auditing the Stone experiment separately from matched Copper draws."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_openings as openings

ASK = "EE-AI 21 p2 next next.print classic_lua epoch.advance from=1 to=2 t=32"
PAY = "EE-AI 46 p2 next next.cmd research n=1 a=2 b=1 first=128 result=ok reason=none |"
WAIT = "EE-AI 32 p2 next next.print classic_lua shortage.wait class=inf02_spearman army=19 strength=150 threat=100"
BUY = "EE-AI 40 p2 next next.cmd train n=1 a=2024 b=1 ids=ee first=21 result=ok reason=none |"


class Openings(unittest.TestCase):
    def test_single_stalled_control_and_repeated_extension(self):
        row = dict(seed=4, seat=2, offset=0, policy="home", result="loss")
        test = dict(row, policy="test", offset=5, result="cap")
        self.assertEqual([(4, 2, 5, "test")], openings.unfinished([row, test], True))
        cap = dict(row, result="cap")
        rows = [cap, dict(row, policy="first"), dict(row, policy="second")]
        self.assertEqual([(4, 2, 0, "home")], openings.unfinished(rows, False))

    def test_follow_every_timeout_without_replaying_a_shared_control_twice(self):
        row = dict(seed=5, seat=1, offset=0, policy="home", result="cap")
        pair = [row, dict(row, policy="trial")]
        self.assertEqual([], openings.unfinished(pair, False))
        more = pair + [dict(row, offset=1, policy="trial"), dict(row, offset=5, policy="trial", result="win")]
        self.assertEqual([(5, 1, 0, "home"), (5, 1, 0, "trial"), (5, 1, 1, "trial")],
                         openings.unfinished(more, True, all_caps=True))

    def test_count_only_paid_orders_before_purchase(self):
        raft = BUY.replace("2024", "2001")
        boat = BUY.replace("2024", "2000")
        rows = [BUY.replace("40", "10"), ASK, WAIT, WAIT, BUY, BUY.replace("ok", "fail"), raft, PAY,
                BUY.replace("40", "54"), boat.replace("40", "57"), boat.replace("p2", "p1")]
        r = openings.orders(rows, 2, 60)
        self.assertEqual((21, 32, 46, 2), (r["request_ms"], r["wait_ms"], r["pay_ms"], r["waits"]))
        self.assertEqual((19, 100), (r["army_at_wait"], r["threat_at_wait"]))
        self.assertEqual((1, 1, 1), (r["spear_pre"], r["raft_pre"], r["boats_paid"]))
        self.assertIsNone(openings.orders([ASK, WAIT], 2, 30)["wait_ms"])

    def test_wait_must_be_for_a_pending_advance(self):
        for rows in ([WAIT], [ASK, PAY, WAIT], [ASK, WAIT.replace("army=19", "x")]):
            with self.assertRaises(ValueError):
                openings.orders(rows, 2, 100)

    def test_observer_may_only_add_its_own_prints(self):
        with TemporaryDirectory() as temp:
            root = Path(temp)
            a, b = root/"a", root/"b"
            for d in (a, b):
                d.mkdir()
                (d/"ticks").write_text("1234")
            run = SimpleNamespace(path=a, seat=2)
            (b/"game.log").write_text(ASK+"\n")
            note = "EE-AI 25 p2 next next.print classic_lua advance.price id=2 cost=10"
            for message in (note, note.replace("p2", "p1"), note.replace("next.print", "next.cmd"), BUY):
                (a/"game.log").write_text(ASK+"\n"+message+"\n")
                if message == note:
                    openings.audit.check_replay(run, b, observation="advance.price")
                else:
                    with self.assertRaises(ValueError):
                        openings.audit.check_replay(run, b, observation="advance.price")


if __name__ == "__main__":
    unittest.main()
