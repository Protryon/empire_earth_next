"""Receipt and defense sample accounting for the move retry study."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from copper_returns import moves


def command(ms, n=4, x=29, code="ok", first=14):
    return f"EE-AI {ms} p2 next next.cmd move n={n} a={x} b=22 ids=73184a03 first={first} result={code} reason=none"


def group(ms, mode, goal=29):
    return f"EE-AI {ms} p2 next next.print group id=12 task=defend state={mode} units=4 tx={goal} ty=22"


class ReturnsTest(unittest.TestCase):
    def test_rapid_moves(self):
        lines = [command(0), command(1000, n=2), command(1600), command(3201),
                 command(3600, x=0), command(3900), command(4000, code="refused"),
                 command(4200, first=13), command(4400), command(6000)]
        data = moves(lines, 2, 5999)
        self.assertEqual([data[k] for k in ("orders", "moves", "rapid", "units", "max_repeats")], [8, 7, 2, 8, 2])
        self.assertEqual(moves(lines, 1, 6000)["moves"], 0)
        self.assertEqual(moves(lines, 2, 5999, start=1600)["rapid"], 1)

    def test_caller(self):
        probe = ("EE-AI 2000 p2 next next.print classic_lua company.sent source=leg role=pool "
                 "task=defend state=fighting")
        data = moves([command(1000), probe, command(2000), command(3000)], 2, 4000)
        self.assertEqual((data["rapid"], data["pool"], data["other"]), (2, 1, 1))

    def test_follow_one_fight(self):
        lines = [group(0, "fighting"), group(30000, "moving"), group(61000, "fighting"),
                 group(91000, "arrived"), group(120000, "fighting"), group(150000, "fighting"),
                 group(190000, "moving"), group(220000, "fighting"), group(250000, "moving", 21)]
        data = moves(lines, 2, 250000)
        self.assertEqual([data[k] for k in ("posts", "fights", "held", "resumed", "returned")], [9, 3, 1, 1, 1])


if __name__ == "__main__":
    unittest.main()
