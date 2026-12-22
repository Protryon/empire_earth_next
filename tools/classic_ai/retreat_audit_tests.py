"""Trace integrity and retreat direction checks for the Classic diagnostic overlay."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import retreat_audit as audit


def trace():
    return [
        "EE-AI 45 p2 - next.print classic_lua militia run citizens=12",
        "EE-AI 50 p1 - next.print classic_lua militia run citizens=0",
        "EE-AI 50 p1 next next.cmd move n=3 a=7 b=9",
        "EE-AI 80 p1 - next.print classic_lua militia run citizens=2",
        "EE-AI 80 p1 next next.cmd move n=2 a=4 b=9 ids=ed74208a first=1 result=ok",
        "EE-AI 80 p1 - next.print classic_lua militia.path x=4 y=9 count=2 start=1 units=1:7:2:move",
        "EE-AI 80 p1 - next.print classic_lua militia.path x=4 y=9 count=2 start=2 units=2:3:1:gather",
    ]


class RetreatAuditTests(unittest.TestCase):
    def test_only_selected_players_militia_moves(self):
        self.assertEqual(list(audit.orders(trace(), 1)), [
            (80, (4, 9), {1: (7, 2, "move"), 2: (3, 1, "gather")}),
        ])

    def test_require_full_matching_receipts(self):
        for old, new in (("n=2 ", "n=1 "), ("result=ok", "result=refused"), ("first=1", "first=2"),
                         ("ed74208a", "ed74208b"), ("a=4", "a=3"), ("start=2", "start=1"),
                         ("units=2", "units=1"), ("count=2", "count=1")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                list(audit.orders([line.replace(old, new) for line in trace()], 1))
        for i in (3, 4, 5, 6):
            lines = trace()
            del lines[i]
            with self.subTest(removed=i), self.assertRaises(ValueError):
                list(audit.orders(lines, 1))

    def test_reversal_uses_current_tile_action_and_elapsed_time(self):
        moves = [
            (10, (4, 4), {k: (1, 4, "gather") for k in range(1, 6)}),
            (8010, (8, 4), {1: (5, 4, "move"), 2: (6, 6, "move"),
                            3: (6, 4, "gather"), 4: (3, 4, "move")}),
            (8011, (8, 4), {1: (5, 4, "move"), 5: (5, 4, "move")}),
            (12000, (4, 4), {1: (6, 4, "move")}),
        ]
        result = audit.summarize(moves, details=True)
        self.assertEqual([m["reversals"] for m in result.pop("moves")], [0, 1, 0, 1])
        self.assertEqual(result, dict(orders=4, workers=12, repeated=6, moving=5, same_goal=1,
                                      reversals=2, max_reversals=1, workers_reversed=1))

    def test_count_only_orders_between_samples_and_keep_the_previous_goal(self):
        moves = [
            (1000, (0, 2), {1: (3, 2, "move"), 2: (3, 3, "move")}),
            (9000, (7, 2), {1: (2, 2, "move")}),
            (9001, (0, 2), {1: (3, 2, "move")}),
        ]
        result = audit.summarize(moves, details=True, after_ms=1000, until_ms=9000)
        self.assertEqual(result["moves"], [dict(ms=9000, goal=(7, 2), workers=1, reversals=1)])
        self.assertEqual(result["workers_reversed"], 1)
        self.assertEqual(audit.summarize(moves, after_ms=9001)["orders"], 0)

    def test_window_still_checks_later_receipts(self):
        with self.assertRaisesRegex(ValueError, "missing militia.path"):
            audit.summarize(audit.orders(trace()[:-1], 1), until_ms=79)

    def test_only_extra_probe_lines_may_differ(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for d in (root / "control", root / "candidate"):
                d.mkdir()
                (d / "ticks").write_text("tick\n")
                (d / "economy.json").write_text("{}")
                (d / "game.log").write_text("ordinary\n")
            trial = root / "candidate"
            log = trial / "game.log"
            log.write_text("ordinary\nEE-AI 1 p1 next next.print classic_lua temple.order busy=0\n"
                           + trace()[-1] + "\n")
            self.assertEqual(audit.check_pair(root), log)
            for name in ("game.log", "ticks", "economy.json"):
                path = trial / name
                original = path.read_text()
                path.write_text(original + "changed\n")
                with self.subTest(name=name), self.assertRaises(ValueError):
                    audit.check_pair(root)
                path.write_text(original)


if __name__ == "__main__":
    unittest.main()
