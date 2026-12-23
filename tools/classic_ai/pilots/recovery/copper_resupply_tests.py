"""The estimate uses one price and one income snapshot, independent of later rolls."""
from fractions import Fraction
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_resupply as study


def sample(ms, **extra):
    return dict(ms=ms, goal=(800, 0, 0, 1000, 1000), stock=(1000, 100, 0, 900, 600),
                rate=(100, 0, 0, 40, 80), epoch=3, size=25, share=1000, queued=0, strength=200,
                threat=0) | extra


SOLDIER = dict(name="rider", cost=(100, 0, 0, 100, 0), requests=1, production=1, cash=1, free=1, budget=0)


class Observations(unittest.TestCase):
    def test_protect_the_longest_wait_and_require_income(self):
        self.assertTrue(study.spare(sample(1), SOLDIER["cost"]))
        for cost in [(100, 0, 0, 101, 0), (50, 0, 0, 0, 1), (10, 0, 0, 0, 0),
                     (1001, 0, 0, 1, 0), (1, 101, 0, 1, 0)]:
            self.assertFalse(study.spare(sample(1), cost))
        self.assertFalse(study.spare(sample(1, share=900), SOLDIER["cost"]))
        self.assertFalse(study.spare(sample(1, rate=(100, 0, 0, 0, 80)), SOLDIER["cost"]))
        self.assertEqual(study.time_left([10, 10], [4, 5], [4, 3]), Fraction(5, 3))

    def test_only_idle_unfunded_requests_count(self):
        records = [(sample(1), [SOLDIER, SOLDIER | dict(name="archer")]), (sample(2, queued=2), [SOLDIER]),
                   (sample(3), [SOLDIER | dict(requests=0)]), (sample(4), [SOLDIER | dict(cash=0)]),
                   (sample(5), [SOLDIER | dict(budget=1), SOLDIER]), (sample(study.PERIOD), [SOLDIER])]
        data, = study.summarize(records, 0, study.PERIOD)
        self.assertEqual((data["checks"], data["idle"], data["requests"], data["stocked"]), (5, 4, 3, 2))
        self.assertEqual((data["blocked"], data["authorized"], data["spare"], data["first_ms"]), (1, 1, 1, 1))
        for bad in ([], records[::-1], records*2):
            with self.assertRaises(ValueError):
                list(study.summarize(bad, 0, study.PERIOD))

    def test_only_this_players_two_named_diagnostics_are_ignored(self):
        with TemporaryDirectory() as d:
            base = Path(d)
            alt = base/"second"
            alt.mkdir()
            for p in (base, alt):
                (p/"ticks").write_bytes(b"example")
            game = SimpleNamespace(path=base, seat=2)
            diagnostic = "EE-AI 601 p2 next next.print classic_lua forces.supply units=12"
            lines = ["start", diagnostic, diagnostic.replace("supply", "options"), "end"]
            with patch.object(study.panel.audit.extension_rows, "events",
                              side_effect=lambda p: ["start", "end"] if p == base else lines):
                study.panel.audit.check_replay(game, alt, observation=study.SUPPLY)
                for bad in [diagnostic.replace("p2", "p1"), diagnostic.replace("supply", "supply_more"), "changed"]:
                    lines[1] = bad
                    with self.assertRaises(ValueError):
                        study.panel.audit.check_replay(game, alt, observation=study.SUPPLY)


if __name__ == "__main__":
    unittest.main()
