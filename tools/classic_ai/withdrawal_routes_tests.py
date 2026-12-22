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
    def test_group_exposure_and_fire_only_on_the_original_raiders(self):
        lines = [line.replace("militia.path ", "militia.path victim=2 vx=5 vy=0 ")
                 .replace("1:0:0:move", "1:0:0:gather") for line in events()]
        lines.insert(0, "EE-AI 100 p1 - next.print classic_lua militia.screen sent=2")
        lines.extend([
            "EE-AI 400 p2 combat hit source=91 victim=30 owner=1",
            "EE-AI 500 p1 combat hit source=1 victim=31 owner=2",
            "EE-AI 600 p1 combat hit source=1 victim=40 owner=1",
            "EE-AI 12100 p1 combat hit source=1 victim=30 owner=2",
        ])
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "game.log"
            log.write_text("\n".join(lines))
            self.assertEqual(routes.group_response(log, 1, 2), dict(
                orders=1, selections=2, gathering=2, moving=0, within_four=1, exposed=1, outside_both=1,
                gathering_outside_both=1, repeat=0, observed=1, hit_in_4s=0, hit_in_12s=1, screen=1,
                screen_and_hit=1))
            self.assertEqual(routes.group_response(log, 1, 3)["orders"], 0)
            log.write_text("\n".join(lines[:-1]))
            self.assertEqual(routes.group_response(log, 1, 2)["observed"], 0)
            log.write_text("\n".join(lines + [lines[4].replace("vx=5", "vx=6")]))
            with self.assertRaisesRegex(ValueError, "inconsistent victim"):
                routes.group_response(log, 1, 2)

    def test_range_allowance_and_repeat_at_the_boundary(self):
        lines = [line.replace("militia.path ", "militia.path victim=2 vx=4 vy=0 ")
                 .replace("30:5:0:0", "30:3:0:0") for line in events()[:7]]
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "game.log"
            log.write_text("\n".join(lines + [line.replace("EE-AI 100 ", "EE-AI 12100 ") for line in lines]))
            result = routes.group_response(log, 1, 2)
            self.assertEqual(result["orders"], 2)
            self.assertEqual(result["observed"], 1)
            self.assertEqual(result["exposed"], 4)
            self.assertEqual(result["within_four"], 4)
            self.assertEqual(result["repeat"], 2)
            with self.assertRaisesRegex(ValueError, "positive"):
                routes.group_response(log, 1, 0)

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
