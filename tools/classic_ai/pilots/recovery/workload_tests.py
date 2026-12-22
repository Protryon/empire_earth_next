from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import workload


def row(ms, got, stock, cutting):
    return dict(ms=ms, wood=got, stock_wood=stock, gather_wood=cutting)


class Workload(unittest.TestCase):
    def test_consumption_and_late_exit(self):
        first = [row(0, 0, 100, 4), row(30000, 20, 90, 2), row(60000, 30, 100, 0)]
        short = [row(0, 0, 100, 0), row(15000, 0, 80, 0)]
        games = [(first, [(1, 1), (30000, 2), (60000, 21)]), (short, [(0, 0)])]
        out = workload.summarize(games, 0, 60000)
        self.assertEqual(out["seats"], 2)
        self.assertEqual(out["observed_ms"], 75000)
        self.assertEqual(out["wood_per_min"], 24)
        self.assertEqual(out["used_per_min"], 40)
        self.assertEqual(out["wood_per_cutter_min"], 15)
        self.assertEqual(out["builders_max"], 2)
        self.assertEqual(out["cutters_p50"], 2)
        self.assertIsNone(workload.summarize(games, 60000, 120000))

    def test_selects_candidate_and_counts_work_in_progress(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / "config.json").write_text('{"seeds":[517],"candidate_seat":2}')
            (root / "economy.csv").write_text("ms,seat,wood,stock_wood,gather_wood\n"
                                              "0,local,0,0,9\n0,opponent,0,0,2\n1000,opponent,3,3,1\n")
            (root / "game.log").write_text("EE-AI 1 p1 cp builders unbuilt=7 built=2 act build=3\n"
                                           "EE-AI 2 p2 cp builders unbuilt=3 built=1 act build=2\n")
            identity, (rows, builders) = workload.samples(root)
        self.assertEqual(identity, (517, 2))
        self.assertEqual(builders, [(2, 4)])
        self.assertEqual([r["gather_wood"] for r in rows], [2, 1])

    def test_bad_timestamps_and_no_work(self):
        empty = row(0, 0, 0, 0)
        with self.assertRaises(ValueError):
            workload.summarize([([empty, empty], [(0, 0)])], 0, 1)
        out = workload.summarize([([empty, row(1, 0, 0, 0)], [(0, 0)])], 0, 10)
        self.assertIsNone(out["wood_per_cutter_min"])


if __name__ == "__main__":
    unittest.main()
