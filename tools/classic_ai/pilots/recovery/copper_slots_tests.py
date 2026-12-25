"""Evidence for what is available before a Classic group departs."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_slots as slots


def report(**fields):
    return dict(dict(ms=110, elapsed="10", group="4", state="early", unit="catapult",
                     have="4", open="6", free="0", requested="17", tech="1", sites="2",
                     affordable="0", pop="45", max="80"), **fields)


class SlotChecks(unittest.TestCase):
    def test_separates_available_troops_from_unfilled_requests(self):
        rows = [report(ms=101, elapsed=1, state="wait"), report(),
                report(unit="cavalry", have=0, open=0, free=8, affordable=1, tech=-1)]
        self.assertEqual(slots.snapshots([report(group=5)] + rows, 4), rows)

    def test_allows_a_deadline_without_periodic_updates(self):
        only = report(state="time", open=1, have=0)
        self.assertEqual(slots.snapshots([only], 4), [only])

    def test_requires_at_least_one_open_slot_at_release(self):
        for case in ([], [report(group=3)], [report(state="wait")],
                     [report(ms=103, elapsed=3, state="wait"), report(open=0)]):
            with self.subTest(case=case), self.assertRaises(ValueError):
                slots.snapshots(case, 4)

    def test_rejects_mixed_clocks_multiple_releases_and_repeated_classes(self):
        for changes in ({}, {"elapsed": 9}, {"ms": 109, "elapsed": 9},
                        {"ms": 111, "elapsed": 11}, {"state": "time"},
                        {"state": "wait"}, {"pop": 46}, {"max": 91}):
            other = report(unit="pilum", **changes) if changes else report()
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                slots.snapshots([report(), other], 4)

    def test_rejects_corrupted_counts_and_flags(self):
        for changes in ({"free": -1}, {"tech": 4}, {"affordable": 2}, {"sites": -1},
                        {"elapsed": 111}, {"requested": -1}, {"unit": ""}, {"open": 0, "have": 0}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                slots.snapshots([report(unit="soldier"), report(**changes)], 4)

    def test_unknown_overlay_cannot_pass_as_an_instrumented_game(self):
        with self.assertRaises(ValueError):
            list(slots.observe(None, 123, 1, 0, 4, "unknown"))


if __name__ == "__main__":
    unittest.main()
