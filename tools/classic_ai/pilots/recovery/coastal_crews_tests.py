"""A naval hit must explain the first shorter worker retreat."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import coastal_crews as coast


class Recall(unittest.TestCase):
    boat = "EE-AI 505 p1 - next.print classic_lua coast.hit victim=boat at=9,57 range=600 close=0"
    zone = "EE-AI 505 p1 - next.print classic_lua militia.zone at=9,57 source=naval flee=8"
    move = "EE-AI 712 p1 next next.cmd move n=1 first=105 result=ok"
    alert = "EE-AI 712 p1 next next.print classic_lua flee n=1 zones=2"

    def test_single(self):
        rec, danger = coast.recalls([self.boat, self.zone, self.move, self.alert], 1, 900)
        self.assertEqual(coast.first_omitted(rec, {}, danger, {"boat"}), (712, {105}, 1))
        self.assertEqual(coast.first_omitted(rec, rec, danger, {"boat"}), (None, set(), 0))
        self.assertEqual(coast.recalls([self.boat, self.zone, self.move, self.alert], 2, 900), ({}, []))

    def test_bad_receipt(self):
        for log in ([self.boat], [self.boat, self.zone.replace("flee=8", "flee=4")],
                    [self.move.replace("ok", "rejected"), self.alert], [self.alert],
                    [self.move, self.alert.replace("n=1", "n=2")],
                    [self.move.replace("712", "700"), self.alert]):
            with self.subTest(log=log), self.assertRaises(ValueError):
                coast.recalls(log, 1, 900)

    def test_regular_game(self):
        with tempfile.TemporaryDirectory() as name:
            root = Path(name)
            control, trial = root / "before" / "12", root / "after" / "12"
            for d in (control, trial):
                d.mkdir(parents=True)
            with self.assertRaises(ValueError):
                coast.recalls([self.boat, self.zone], 1, 900, observed=False)
            header = "seed,seat,policy,first_changed_tick_ms,last_sample_ms\n"
            positions = root / "positions.csv"
            positions.write_text(header + "12,1,after,800,65000\n")
            (control / "game.log").write_text("\n".join([self.zone, self.move, self.alert]) + "\n")
            (trial / "game.log").write_text(
                self.zone + "\nEE-AI 1111 p1 - deposit unit=105 amount=15\n"
                "EE-AI 61500 p1 - deposit unit=105 amount=10\n"
                "EE-AI 62400 p1 - deposit unit=106 amount=100\n"
                "EE-AI 65001 p1 - deposit unit=105 amount=100\n")
            r, = coast.from_start(positions, control.parent, trial.parent)
            self.assertIsNone(r["boats"])
            self.assertEqual((r["spared"], r["follow_ms"], r["new_deposits"], r["new_deposits_10m"]),
                             (1, 64288, 15, 25))
            for tick in ("", "711", "1810"):
                positions.write_text(header + f"12,1,after,{tick},65000\n")
                with self.subTest(tick=tick), self.assertRaises(ValueError):
                    list(coast.from_start(positions, control.parent, trial.parent))

    def test_explain_first_recall(self):
        old, new = {120: {1}, 7000: {2, 3}}, {120: {1}, 7000: {2}}
        seen = [(5000, {"close": "0", "victim": "boat"})]
        self.assertEqual(coast.first_omitted(old, new, seen, {"boat"}), (7000, {3}, 1))
        for a, b, hit in ((old, new, []), (new, old, seen), (old, {120: {1}, 7000: {4}}, seen),
                          (old, new, [(7001, seen[0][1])]), (old, new, [(5000, {"close": "1", "victim": "boat"})]),
                          (old, new, [(5000, {"close": "0", "victim": "citizen"})])):
            with self.assertRaises(ValueError):
                coast.first_omitted(a, b, hit, {"boat"})


if __name__ == "__main__":
    unittest.main()
