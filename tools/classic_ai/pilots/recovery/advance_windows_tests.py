"""Verify matched windows, partial training, late summaries and second-seat economics."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import advance_windows as windows


class Windows(unittest.TestCase):
    def test_positions_and_partially_accepted_batches(self):
        lines = [
            f"EE-AI {ms} p{seat} next next.cmd train n={n} a={tech} b=5 result={status} reason=none"
            for ms, seat, n, tech, status in [(19, 2, 3, 1, "ok"), (20, 2, 2, 1, "ok"), (23, 1, 3, 2, "ok"),
                                              (24, 2, 1, 2, "ok"), (32, 2, 0, 1, "failed"), (40, 2, 1, 3, "ok"),
                                              (41, 2, 5, 2, "ok")]
        ]
        for ms in (21, 39, 42):
            lines.append(f"EE-AI {ms} p2 next next.print classic_lua purchases pending=6/0/0/0 paused=0 "
                         "raid=7 refused=0 deferred=[reserve_iron=5 gold=1]")
        stats = windows.receipts(lines, 2, 20, 40, {1: "soldiers", 2: "citizens", 3: "other"})
        self.assertEqual(stats, dict(queued_soldiers=2, queued_citizens=1, queued_other=1, reports=2,
                                     gold_short=2, iron_short=0, gold_held=0, iron_held=2))

    def test_actual_technology_ids(self):
        classes = windows.training()
        self.assertEqual(classes[8034], "soldiers")
        self.assertEqual(classes[1074], "citizens")

    def test_bad_receipts_and_incomplete_pairs(self):
        for n, tech in [(0, 1), (1, 3)]:
            with self.assertRaisesRegex(ValueError, "invalid training"):
                windows.receipts([f"EE-AI 1 p1 next next.cmd train n={n} a={tech} b=1 result=ok"], 1, 1, 1, {1: "other"})
        a = dict(seed="7", seat=1, policy="same", project_ms=1, sample_ms=5)
        for rows in ([a], [a, dict(a, seat=2, policy="alt")], [a, dict(a, policy="alt", sample_ms=6)]):
            with self.assertRaisesRegex(ValueError, "two policies"):
                list(windows.report(None, rows, {}))
        self.assertEqual(list(windows.report(None, [dict(a, policy=k, project_ms="") for k in "ab"], {})), [])

    def test_first_action_sets_both_clocks(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            stages = []
            for k in "ab":
                folder = root / "7" / f"2-{k}"
                folder.mkdir(parents=True)
                stages.append(dict(seed="7", seat=2, policy=k, project_ms=24 if k == "a" else 20, sample_ms=45))
                extra = "19,opponent,5,17,6,4,5\n" if k == "b" else ""
                (folder / "economy.csv").write_text(
                    "ms,seat,epoch,army,lost_army,stock_gold,stock_iron\n"
                    "17,opponent,5,24,6,4,5\n" + extra + "20,opponent,5,28,10,8,9\n"
                    "45,local,5,17,3,85,89\n45,opponent,6,35,20,17,18\n")
                (folder / "game.log").write_text("EE-AI 22 p2 next next.cmd train n=1 a=9 b=1 result=ok\n")
            rows = list(windows.report(root, stages, {9: "soldiers"}))
            self.assertEqual(len(rows), 2)
            for r in rows:
                self.assertEqual((r["initial_ms"], r["project_ms"], r["queued_soldiers"]), (17, 20, 1))
                self.assertEqual((r["start_army"], r["end_army"], r["army_losses"]), ("24", "35", 14))
            with self.assertRaisesRegex(ValueError, "missing sample"):
                list(windows.report(root, [dict(s, sample_ms=46) for s in stages], {}))


if __name__ == "__main__":
    unittest.main()
