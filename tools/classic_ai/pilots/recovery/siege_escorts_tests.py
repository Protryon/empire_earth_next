"""Issued slots and missing units cannot shield a gun."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_escorts as screen


def entry(ms, msg):
    return f"EE-AI {ms} p1 next next.print classic_lua army.{msg} | f=0 w=0 s=0 g=0 i=0"


def group(guns=1, foot=4, suffix=""):
    army = ["gun_siege04_catapult"]*guns + ["inf04_phalanx"]*foot
    ids = [str(i+81) for i in range(len(army))]
    typed = ",".join(f"{i}:{t}" for i, t in zip(ids, army, strict=True))
    return [entry(10, f"attack id=7 kind=0 mission=2 target=2 size=25 held=0 slots=25{suffix}"),
            entry(30, f"march id=7 n={len(ids)} at=1 ids={typed}"),
            entry(30, f"roster id=7 lost=2 at=4,6 units={','.join(ids)}")]


class Departure(unittest.TestCase):
    def test_epoch_at_the_order(self):
        history = {"1": [20, 29, 30], "2": [20, 31]}
        self.assertEqual(screen.era(history, 1, 30), 2)
        self.assertEqual(screen.era(history, 2, 30), 0)
        for times in ([], [32], [20, 29, 28]):
            with self.assertRaisesRegex(ValueError, "epoch times"):
                screen.era({"1": times}, 1, 30)

    def test_only_marching_units_count(self):
        (row, roster), = screen.deployments(group(), 1)
        self.assertEqual((row["requested"], row["units"], row["lost_before"]), (25, 5, 2))
        self.assertEqual((row["others"], row["guns"], row["thin"]), (4, 1, 1))
        self.assertEqual(len(roster), 5)
        self.assertFalse(list(screen.deployments(group(), 2)))

    def test_one_gun_floor_and_larger_columns(self):
        for guns, foot, thin in ((0, 2, 0), (1, 5, 0), (2, 5, 1), (2, 6, 0), (3, 8, 1), (3, 9, 0)):
            (row, _), = screen.deployments(group(guns, foot), 1)
            self.assertEqual(row["thin"], thin)

    def test_exclude_missing_guns_other_missions_and_incomplete_clocks(self):
        self.assertFalse(list(screen.rows(group(0), 1, 999999, {})))
        for suffix in (" navy", " air"):
            self.assertFalse(list(screen.rows(group(suffix=suffix), 1, 999999, {})))
        self.assertFalse(list(screen.rows(group(), 1, 300029, {})))
        row, = screen.rows(group(), 1, 900029, {})
        self.assertEqual((row["seconds"], row["exchange"]), (300, 0))
        self.assertEqual(len(list(screen.rows(group(), 1, 900030, {}))), 2)

    def test_inconsistent_order_or_loss_count(self):
        with self.assertRaisesRegex(ValueError, "duplicate territory"):
            list(screen.deployments(group()[:1]+group(), 1))
        with self.assertRaisesRegex(ValueError, "earlier request"):
            list(screen.deployments([line.replace("EE-AI 10 ", "EE-AI 99 ") for line in group()], 1))
        with self.assertRaisesRegex(ValueError, "different losses"):
            list(screen.deployments(group()+[entry(30, "roster id=7 lost=5 units=90")], 1))


if __name__ == "__main__":
    unittest.main()
