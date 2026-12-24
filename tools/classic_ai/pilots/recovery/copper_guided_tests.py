"""The speed comparison only accepts runs of the same complete game."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_guided as guided


class ProfilePairs(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = Path(temp.name)
        self.roots = (folder/"plain", folder/"guided")
        self.a, self.b = (root/"rnghome00"/"12" for root in self.roots)
        self.write(self.a, 10, "a")
        self.write(self.b, 8, "b")

    def write(self, path, seconds, build):
        path.mkdir(parents=True)
        config = dict(seeds=[int(path.name)], exe=build, candidate_seat=2, seconds=1)
        (path/"config.json").write_text(json.dumps(config))
        report = dict(setup={"seed": int(path.name)}, samples=[dict(ms=0, wall=seconds/2)],
                      game_ms=1120, outcome="time-cap", pt=4, wall_seconds_game=seconds,
                      wall_seconds=seconds+1, wall_phases=[])
        (path/"report.json").write_text(json.dumps(report))
        (path/"ticks").write_bytes(b"CT 1 ms=500\nCT 2 ms=1000\n")
        (path/"game.log").write_text(f"EE-AI 1 profile {seconds}\nEE-AI 1 order\nEE-GAME 2 deaths\n")

    def change(self, filename, **values):
        path = self.b/filename
        obj = json.loads(path.read_text())
        obj.update(values)
        path.write_text(json.dumps(obj))

    def test_wall_times_and_profiler_lines_can_differ(self):
        pair, = guided.paired(*self.roots)
        self.assertEqual((pair["seat"], pair["ticks"], pair["events"]), (2, 2, 2))
        self.assertEqual((pair["plain_total"], pair["guided_total"], pair["throughput_pct"]), (11, 9, 25))

    def test_game_content_must_agree(self):
        for filename, values in [
            ("ticks", ["1\n3\n", ""]),
            ("game.log", ["EE-AI 1 order\n", "EE-AI 1 other\nEE-GAME 2 deaths\n"]),
        ]:
            path = self.b/filename
            old = path.read_bytes()
            for value in values:
                path.write_text(value)
                with self.assertRaises(ValueError):
                    guided.comparison(self.a, self.b)
            path.write_bytes(old)
        self.change("report.json", samples=[dict(ms=2, wall=5)])
        with self.assertRaises(ValueError):
            guided.comparison(self.a, self.b)

    def test_mismatched_settings_or_build(self):
        for change in (dict(exe="a"), dict(seeds=[13]), dict(candidate_seat=1)):
            old = (self.b/"config.json").read_bytes()
            self.change("config.json", **change)
            with self.assertRaises(ValueError):
                guided.comparison(self.a, self.b)
            (self.b/"config.json").write_bytes(old)

    def test_missing_pair_and_mixed_programs(self):
        self.write(self.a.parent/"14", 10, "a")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            list(guided.paired(*self.roots))
        self.write(self.b.parent/"14", 8, "c")
        with self.assertRaisesRegex(ValueError, "mixed"):
            list(guided.paired(*self.roots))

    def test_reject_unusable_times(self):
        for value in (0, -1, 10, float("nan")):
            self.change("report.json", wall_seconds_game=value)
            with self.assertRaisesRegex(ValueError, "runtime"):
                guided.comparison(self.a, self.b)

    def test_matching_truncated_traces_do_not_count(self):
        for run in (self.a, self.b):
            (run/"ticks").write_text("CT 1 ms=10\n")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            guided.comparison(self.a, self.b)


if __name__ == "__main__":
    unittest.main()
