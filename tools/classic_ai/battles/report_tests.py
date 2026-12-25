"""One matched position gets one vote, even when the smoke test repeats it."""
from dataclasses import asdict, replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import report
from scenarios import cases, siege


class Panels(unittest.TestCase):
    def setUp(self):
        tmp = TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.case = siege(1)
        self.setup = dict(seconds=120, exe="one", overlay="settings",
                          arena={"Plains.rmv": "abc", "Plains Small.rmv": "def", "Tourney Common Initial Units.rmv": "ghi"},
                          harness={"engagement.lua":"script"})
        self.rows = {}
        self.control = dict(initial="same", replay="one", outcome="lost", guns_lost=4,
                            attacking="guns", defending="horse")
        self.trial = self.control | dict(replay="two", outcome="clear", guns_lost=2)

    def panel(self, name, games, rows, **meta):
        d = self.root / name
        d.mkdir()
        (d / "setup.json").write_text(json.dumps(self.setup | meta))
        (d / "cases.json").write_text(json.dumps([asdict(c) for c in games]))
        self.rows[d] = rows
        return d

    def compare(self):
        with patch.object(report.score, "score", side_effect=lambda root, quiet: self.rows[root]):
            return report.groups(list(self.rows), "order", ("rush","classic"), ("guard",))

    def test_duplicate_is_not_an_independent_match(self):
        a = replace(self.case, order="rush")
        self.panel("one", [a,self.case,a], [self.control,self.trial,self.control])
        self.panel("two", [replace(a,label="dup"),self.case], [self.control,self.trial])
        data = self.compare()
        self.assertEqual(len(data[("horse",)]), 1)
        rows = list(report.differences(data, ["guard"], ("rush","classic"), ["clear","guns_lost"]))
        self.assertEqual((rows[0]["pairs"],rows[0]["higher"],rows[1]["lower"],rows[1]["mean_delta"]), (1,1,1,-2))

    def test_different_horizon_cannot_be_pooled(self):
        self.panel("one", [self.case], [self.trial])
        self.panel("two", [replace(self.case,order="rush")], [self.control], seconds=150)
        with self.assertRaisesRegex(ValueError, "seconds"):
            self.compare()

    def test_arena_mismatch_invalidates_an_otherwise_matched_run(self):
        self.panel("one", [self.case], [self.trial])
        self.panel("two", [replace(self.case,order="rush")], [self.control], arena={"Plains.rmv":"new"})
        with self.assertRaisesRegex(ValueError, "arena"):
            self.compare()

    def test_overview_removes_repeats_before_summing_costs(self):
        a = replace(self.case, seed=2)
        self.panel("a", [a,self.case,a], [self.trial | dict(seed=2), self.control | dict(seed=1),
                                          self.trial | dict(seed=2)])
        with patch.object(report.score, "score", side_effect=lambda root, quiet: self.rows[root]):
            summary, = report.overview(list(self.rows), ["guard"], ["guns_lost","clear"])
        self.assertEqual((summary["guard"],summary["games"],summary["replays"],summary["seeds"]),("horse",2,2,2))
        self.assertEqual((summary["guns_lost"],summary["guns_lost_mean"],summary["guns_lost_median"],
                          summary["clear"]),(6,3,3,1))

    def test_batteries_check_terrain_strength_and_matched_pair_direction(self):
        def compare(rows, mode):
            with patch.object(report, "read", return_value=rows):
                return list(report.batteries([], mode, ["label"], ["rear_kill"]))

        for suite, mode in (("town-budget", "budget"), ("town-varied", "escort")):
            games = list(cases(suite, 1843, 1))[:3]
            rows = [(g, dict(site="tile", rear_kill=int(i==1), label=g.label)) for i,g in enumerate(games)]
            a,b = compare(rows[::-1],mode)
            self.assertEqual((a["control"],a["trial"],a["higher"],b["lower"]), (2,4,1,1))
            with self.assertRaisesRegex(ValueError, "incomplete"):
                compare(rows[:2], mode)
            with self.assertRaisesRegex(ValueError, "duplicate"):
                compare(rows+rows[:1], mode)
            with self.assertRaisesRegex(ValueError, "different staging sites"):
                compare(rows[:2]+[(games[2], rows[2][1] | dict(site="other"))], mode)
            with self.assertRaisesRegex(ValueError, "different"):
                compare(rows, "escort" if mode=="budget" else "budget")
            with self.assertRaisesRegex(ValueError, "shared"):
                compare([(replace(games[0], footprint=()), rows[0][1])], mode)

    def test_divergent_repeat_and_unpaired_start_fail(self):
        self.panel("one", [self.case], [self.trial])
        with self.assertRaisesRegex(ValueError, "unpaired"):
            self.compare()
        self.panel("two", [self.case], [self.trial | dict(replay="different")])
        with self.assertRaisesRegex(ValueError, "repeat"):
            self.compare()

    def test_a_pair_needs_a_common_start(self):
        self.panel("one", [self.case,replace(self.case, order="rush")],
                   [self.trial,self.control | dict(initial="other")])
        with self.assertRaisesRegex(ValueError, "initial"):
            self.compare()


if __name__ == "__main__":
    unittest.main()
