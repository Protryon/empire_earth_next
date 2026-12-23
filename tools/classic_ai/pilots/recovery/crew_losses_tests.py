"""Check the evidence used to label distant jobs and their targets."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_losses as crew


class Losses(unittest.TestCase):
    def test_score_rows_use_common_cutoff_and_second_player(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            scores = root / "pair.csv"
            scores.write_text("seed,seat,policy,last_sample_ms,first_changed_tick_ms\n"
                              "12,2,control,300,99\n12,2,trial,300,99\n")
            for policy, ms in (("control", 301), ("trial", 300)):
                game = root / policy / "12"
                game.mkdir(parents=True)
                (game / "game.log").write_text(
                    f"EE-AI {ms} p2 cp building.lost id=8 unit=b_gate_bronze built=1 x=10 y=2\n"
                    "EE-AI 100 p1 cp building.lost id=9 unit=b_wall_bronze built=1 x=10 y=2\n")
            results = list(crew.paired_rows([(scores, root / "control", root / "trial")]))
            self.assertEqual([(r["policy"], r["seat"], r["through_ms"], r["lost_sites"]) for r in results],
                             [("control", 2, 300, 0), ("trial", 2, 300, 1)])

    def observe(self, *events, until=None):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder)
            (path / "game.log").write_text("".join(f"EE-AI {e} | f=0 w=0 s=0 g=0 i=0\n" for e in events))
            return crew.measure(path, 1, until)

    def test_recall_preserves_original_job_and_previous_hit(self):
        events = [
            "100 p2 combat hit source=99 victim=8 owner=1 x=10 y=2 hp=40",
            "30099 p1 next next.cmd repair n=1 a=8 b=0 ids=dd first=1 result=ok",
            "34000 p1 next next.print classic_lua militia run citizens=1 soldiers=0 raiders=5",
            "34000 p1 next next.cmd move n=1 a=45 b=1 ids=aa first=1 result=ok",
            "39000 p1 next next.death unit=citizen id=1 x=4 y=2 d=25 epoch=2 killer=2:spear:s hit=1000",
            "40000 p1 cp building.lost id=8 unit=b_gate_bronze built=1 x=10 y=2",
            "40000 p2 cp building.lost id=9 unit=b_wall_bronze built=1 x=10 y=2",
        ]
        data = self.observe(*events)
        for k in ("repair", "repair_orders", "repair_targets", "wall", "hit_before_order", "near_site",
                  "lost_sites", "lost_completed",
                  "lost_walls", "lost_built_walls", "recent_repair"):
            self.assertEqual(data[k], 1, k)
        self.assertNotIn("lost_last_10m", data)
        self.assertEqual(self.observe(*events, until=639999)["walls_last_10m"], 1)
        self.assertEqual(self.observe(*events, until=640000)["lost_last_10m"], 0)
        data = self.observe(*events, until=39000)
        self.assertEqual((data["unknown_site"], data["near_site"], data["lost_walls"]), (1, 0, 0))
        self.assertEqual(self.observe(*events, until=38999)["identified"], 0)

    def test_stale_and_unrelated_jobs(self):
        data = self.observe(
            "1 p2 combat hit source=99 victim=8 owner=1 x=10 y=2 hp=40",
            "30001 p1 next next.cmd repair n=1 a=8 b=0 ids=dd first=1 result=ok",
            "30002 p1 next next.cmd repair n=1 a=8 b=0 ids=dd first=2 result=refused",
            "30003 p1 next next.cmd gather n=1 a=8 b=0 ids=ee first=2 result=ok",
            "211002 p1 next next.death unit=citizen id=1 x=3 y=2 d=25 epoch=2 killer=2:spear:s hit=1000",
            "211003 p1 next next.death unit=citizen id=2 x=3 y=2 d=24 epoch=2 killer=2:spear:s hit=1000",
            "212000 p1 cp building.lost id=8 unit=b_wall_bronze built=0 x=10 y=2",
        )
        self.assertEqual((data["identified"], data["distant"], data["repair_orders"], data["repair"]), (2, 1, 1, 1))
        for k in ("gather", "hit_before_order", "near_site", "recent_repair", "lost_built_walls"):
            self.assertEqual(data[k], 0, k)


if __name__ == "__main__":
    unittest.main()
