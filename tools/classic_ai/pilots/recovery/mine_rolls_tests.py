"""Regressions for rerolling a single mine contact in a complete game."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_rolls as m


class Branches(unittest.TestCase):
    def setUp(self):
        self.point = (820, 5, 17, 6)
        self.first = dict(seed="12", seat="2", offset="0", order_ms="820", worker="5",
                          mine="17", guard="6", policy=m.BASE)
        self.next = self.first | dict(policy=m.TOWER)

    def test_select_matching_first_contacts(self):
        points = m.contacts([self.first, self.next])
        self.assertEqual(points, {(12, 2): self.point})
        for changed in (dict(worker="6"), dict(guard="99"), dict(order_ms="821"),
                        dict(seed="13"), dict(offset="1"), dict(policy=m.BASE)):
            with self.subTest(changed=changed), self.assertRaises(ValueError):
                m.contacts([self.first, self.next | changed])
        with self.assertRaises(ValueError):
            m.contacts([self.first, self.next]*2)

    def test_instrumentation_is_limited_to_selected_contacts(self):
        points = m.contacts([self.first, self.next])
        src = "start\n"+m.INSERT
        self.assertEqual(m.instrument(src, points, 0), src)
        changed = m.instrument(src, points, 2)
        self.assertTrue(changed.endswith(m.INSERT))
        self.assertIn("time == 820 and u.id == 5 and site.id == 17", changed)
        self.assertIn("for i = 1, 2 do", changed)
        for code, count in (("", 1), (src*2, 1), (src, -1), (src, 11)):
            with self.assertRaises(ValueError):
                m.instrument(code, points, count)

    def test_orders_on_the_contact_clock(self):
        def train(t, seat=2, result="ok"):
            return f"EE-AI {t} p{seat} next next.cmd train n=1 a=4023 b=1 first=1 result={result}"
        result = m.training([train(819), train(820), train(2000, 1), train(2300, result="refused"),
                             train(60819), train(60820)], 820, 2, {"4023": "inf04_short_sword"})
        self.assertEqual(result["train_total"], 2)
        self.assertEqual(result["train_short_sword"], 2)

    def test_random_prefix_logs_and_earlier_ticks(self):
        with tempfile.TemporaryDirectory() as parent:
            a, b = Path(parent)/"a", Path(parent)/"b"
            for folder in (a, b):
                folder.mkdir()
                (folder/"ticks").write_text("CT 1 ms=701 oos=1\nCT 2 ms=820 oos=7\n")
            prefix = "EE-AI 811 p1 combat hit source=14 victim=5\n"
            (a/"game.log").write_text(prefix+"EE-AI 820 p2 next next.cmd move n=1\n")
            receipt = "EE-AI 820 p2 - next.print classic_lua miner.roll worker=5 mine=17 draws=8,40 | f=10\n"
            (b/"game.log").write_text(prefix+receipt)
            history = {0: 8}
            self.assertEqual(m.same_prefix(b, a, self.point, 2, 2, history), (8, 40))
            self.assertEqual(history, {0: 8, 1: 40})
            for raw in (prefix, prefix+receipt*2, prefix+receipt.replace("8,40", "8,41"),
                        prefix+receipt.replace("8,40", "8"), prefix+receipt.replace("820", "822"),
                        prefix.replace("14", "12")+receipt):
                (b/"game.log").write_text(raw)
                with self.assertRaises(ValueError):
                    m.same_prefix(b, a, self.point, 2, 2, history)
            (b/"game.log").write_text(prefix+receipt)
            (b/"ticks").write_text("CT 1 ms=701 oos=2\n")
            with self.assertRaises(ValueError):
                m.same_prefix(b, a, self.point, 2, 2, history)


if __name__ == "__main__":
    unittest.main()
