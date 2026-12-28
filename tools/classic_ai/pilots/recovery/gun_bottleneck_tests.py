"""Keep price, income, reserve and population limits separate in the gun survey."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gun_bottleneck as report

QUOTE = ("EE-AI 401 p2 next next.print classic_lua gun.quote age=3 army=50 room=3 built=1 idle=1 "
         "have=0 paid=0 tech=true obsolete=false afford=false reserve=1000 fort=true danger=0 "
         "price=150,0,150,0 income=0,0,15,0 | f=0 w=151 s=0 g=135 i=1000")


class Budget(unittest.TestCase):
    def test_price_order_and_a_minute_of_metal(self):
        row = report.game_log.kv(QUOTE)
        for changes, reason, cover in [
            ({}, "gold", 1), (dict(g="134"), "gold", 0), (dict(g="150"), "policy", 0),
            (dict(g="150", afford="true"), "ready", 0), (dict(w="0"), "wood", 0),
            (dict(price="150,150,0,0", i="100", income="0,50,0,0"), "iron", 1),
            (dict(room="2"), "room", 0), (dict(tech="false"), "technology", 0),
            (dict(idle="0"), "busy", 0), (dict(idle="0", built="0"), "site", 0),
        ]:
            with self.subTest(changes=changes):
                self.assertEqual(report.constraint(row | changes), (reason, cover))

    def test_filtered_view_and_stock_after_the_separator(self):
        skip = (("p2", "p1"), ("army=50", "army=31"), ("fort=true", "fort=false"),
                ("paid=0", "paid=1"), ("danger=0", "danger=1"), ("have=0", "have=1"), ("401", "402"))
        lines = [QUOTE.replace(old, new) for old, new in skip] + [QUOTE]
        result, = report.quotes(lines, 2, 401)
        self.assertEqual((result["ms"], result["reason"], result["g"]), ("401", "gold", "135"))

    def test_shorter_observer_must_match_through_its_last_complete_tick(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = (Path(tmp) / suffix for suffix in ("a", "b"))
            a.mkdir()
            b.mkdir()
            (a / "ticks").write_bytes(b"CT ms=3 id=1\nCT ms=4 id=2\n")
            for bad in (b"", b"CT ms=3 id=1", b"CT ms=3 id=2\n"):
                (b / "ticks").write_bytes(bad)
                with self.assertRaises(ValueError):
                    report.prefix(a, b)
            (b / "ticks").write_bytes(b"CT ms=3 id=1\n")
            self.assertEqual(report.prefix(a, b), 3)


if __name__ == "__main__":
    unittest.main()
