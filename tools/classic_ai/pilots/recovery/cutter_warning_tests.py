"""Check the observer against actual worker identities and complete clock intervals."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cutter_warning as warning


def watch(ms, ready=4, ids="1,2"):
    return (f"EE-AI {ms} p2 next next.print classic_lua cutters.watch n=2 ids={ids} foes=9 "
            f"ready={ready} state=attack d2=6 | f=0")


def lost(ms, uid=1, seat=2, killer=1, x=4):
    return (f"EE-AI {ms} p{seat} next next.death unit=female_citizen x={x} y={x} "
            f"killer={killer}:pikeman:- id={uid} | f=0")


class Warning(unittest.TestCase):
    def test_cooldown_starts_on_qualifying_scan_and_needs_a_full_minute(self):
        scans, deaths = warning.signals([watch(50, 0), watch(150), watch(4300),
                                         lost(6150), watch(11000, ids="2,3")], 2, 70000)
        broad = warning.evaluate(scans, deaths, 70000)
        self.assertEqual((broad["warnings"], broad["deaths"], broad["six_seconds"]), (2, 1, 1))
        narrow = warning.evaluate(scans, deaths, 70000, 4)
        self.assertEqual((narrow["warnings"], narrow["deaths"], narrow["six_seconds"]), (2, 1, 1))
        self.assertEqual(warning.evaluate(scans, deaths, 70000, 4, 18)["warnings"], 0)
        self.assertEqual(warning.evaluate(scans, deaths, 70000, 8)["warnings"], 0)

    def test_warning_recurs_but_one_death_counts_once(self):
        scans, deaths = warning.signals([watch(10), watch(60010), lost(60010), lost(60015, 2)], 2, 121000)
        r = warning.evaluate(scans, deaths, 121000)
        self.assertEqual((r["warnings"], r["workers"], r["deaths"], r["six_seconds"]), (4, 2, 2, 1))

    def test_own_crew_and_opposing_player_kills_only(self):
        lines = [watch(0), lost(1, seat=1), lost(3, killer=-1), lost(8, x=-10000), lost(9, 3)]
        self.assertEqual(warning.evaluate(*warning.signals(lines, 2, 61000), 61000)["deaths"], 0)
        for line in (watch(0, ids="2,2"), watch(0, ready=12), watch(0, ids="2")):
            with self.assertRaises(ValueError):
                warning.signals([line], 2, 61000)
        with self.assertRaises(ValueError):
            warning.evaluate(*warning.signals([lost(1), watch(2)], 2, 61000), 61000)

    def test_reject_changed_or_truncated_ticks(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            for label, data in (("a", "CT 1 ms=100\n"), ("b", "CT 1 ms=100\nCT 2 ms=200\n")):
                folder = root / "29" / ("2-" + label)
                folder.mkdir(parents=True)
                (folder / "ticks").write_text(data)
            with self.assertRaises(ValueError):
                list(warning.measure(root, 29, 2, "a", "b"))


if __name__ == "__main__":
    unittest.main()
