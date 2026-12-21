"""Check retreat exposure against issued goals, recorded enemies and victim IDs."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import withdrawal_routes as routes


def events():
    return [
        "EE-AI 100 p1 - next.print classic_lua militia run citizens=2 raiders=2",
        "EE-AI 100 p1 next next.members move ids=ed74208a units=1,2",
        "EE-AI 100 p1 next next.cmd move n=2 a=10 b=0 ids=ed74208a first=1 result=ok",
        "EE-AI 100 p1 - next.print classic_lua militia.path x=10 y=0 count=2 start=1 units=1:0:0:move,2:4:0:gather",
        "EE-AI 100 p1 - next.print classic_lua militia.foes count=2 start=1 units=30:5:0:0",
        "EE-AI 100 p2 - next.print classic_lua militia run citizens=8 raiders=1",
        "EE-AI 100 p1 - next.print classic_lua militia.foes count=2 start=2 units=40:0:8:350",
        "EE-AI 200 p1 next next.death unit=citizen x=4 y=0 d=3 killer=2:spear:s now=move hit=70 id=1",
        "EE-AI 300 p1 next next.death unit=citizen x=6 y=0 d=5 killer=2:spear:s now=move hit=200 id=2",
    ]


class WithdrawalTests(unittest.TestCase):
    def test_finite_segment_and_multiple_raiders(self):
        def risk(*enemies):
            return routes.exposure((0, 1), (10, 1), enemies)
        self.assertEqual(risk((-3, 1, 2), (13, 1, 2)), "clear")
        self.assertEqual(risk((4, 3, 2)), "crossing")
        self.assertEqual(risk((4, 3, 2), (12, 1, 2)), "destination")
        self.assertEqual(risk((11, 1, 2), (1, 1, 2)), "start")
        self.assertEqual(routes.exposure((1, 2), (1, 2), [(4, 3, 2)]), "clear")

    def test_probe_and_worker_receipts_agree(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "game.log"
            log.write_text("\n".join(events()))
            summary = routes.report(log, 1)
            self.assertEqual(summary["orders"], 1)
            self.assertEqual(summary["assignments"], {"start": 1, "crossing": 1})
            self.assertEqual(summary["moving_at_death"], summary["assignments"])
            self.assertEqual(summary["before_contact"], {"crossing": 1})
            self.assertEqual(summary["before_hit_still_moving"], {"crossing": 1})
            self.assertEqual([r["worker"] for r in summary["crossings_before_contact"]], [1])
            log.write_text(log.read_text().replace(" id=1", ""))
            with self.assertRaisesRegex(ValueError, "victim IDs"):
                routes.report(log, 1)

    def test_ruled_out_partial_or_misordered_positions(self):
        lines = events()
        self.assertEqual(routes.raiders(lines, 1)[100], {30: (5, 0, 2), 40: (0, 8, 4.5)})
        for old, new in [("start=2", "start=1"), ("40:", "30:"), ("count=2", "count=3"), ("100", "101")]:
            with self.subTest(new=new), self.assertRaises(ValueError):
                routes.raiders(lines[:6] + [lines[6].replace(old, new)], 1)
        with self.assertRaisesRegex(ValueError, "missing final"):
            routes.raiders(lines[:6], 1)

    def test_disagreeing_files_and_unmatched_workers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "ticks").write_text("original")
            (root / "trial").mkdir()
            (root / "trial/ticks").write_text("changed")
            with self.assertRaisesRegex(ValueError, "identical ticks"):
                routes.report(root / "game.log", 1, root / "trial/game.log")
        move = dict(ms=100, a=2, b=4, n=1, withdrawal="militia")
        with self.assertRaisesRegex(ValueError, "disagrees"):
            routes.classify([(100, (2, 4), {5: (1, 1, "move")})], {100: {3: (1, 2, 3)}},
                            [dict(worker=6, before_contact=move)])

    def test_reversal_before_a_hit_and_different_final_move(self):
        enemy = {10: (4, 4, 2)}
        roster = {5: (5, 4, "move")}
        moves = [(100, (2, 4), roster), (8100, (8, 4), roster), (9400, (8, 4), roster)]
        turn = dict(ms=8100, a=8, b=4, n=1, withdrawal="militia")
        death = dict(worker=5, before_contact=turn, contact_ms=8300, now="move",
                     before_death=dict(turn, ms=9400))
        result = routes.classify(moves, {ms: enemy for ms, _, _ in moves}, [death])
        self.assertEqual(result["repeats"]["assignments"], {"reversal": 1, "same_goal": 1})
        self.assertEqual(result["repeats"]["before_contact"], {"reversal": 1})
        self.assertEqual(result["repeats"]["moving_at_death"], {"same_goal": 1})
        self.assertEqual(result["before_hit_still_moving"], {})


if __name__ == "__main__":
    unittest.main()
