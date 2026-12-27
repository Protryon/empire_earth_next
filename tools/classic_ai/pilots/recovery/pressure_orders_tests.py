"""Check that a causal comparison starts at the first changed decision."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pressure_orders as probe


def note(message, seat=2):
    return f"EE-AI 123 p{seat} next next.print classic_lua {message}"


BACK = note("army.push back why=bled ms=23 sent=7 alive=5 own=94 foe=42 at=5,7")
PRESS = note("army.press id=8 n=5 army=40 power=94 foe=42 floor=48")


class PressureTests(unittest.TestCase):
    def test_follows_first_changed_order(self):
        d = probe.decision(["A", "B", BACK], ["A", "B", PRESS], 2, 125)
        self.assertEqual(d, dict(prefix_lines=2, decision_ms=123, group="8", floor=48, army=40,
                                 at_risk=5, power=94, resistance=42))

    def test_shared_cutoff(self):
        sample = "EE-GAME 120 p2 sample f=17 w=5"
        self.assertIsNone(probe.decision([sample, BACK], [sample, PRESS], 2, 120))
        with self.assertRaisesRegex(ValueError, "missing sample"):
            probe.decision([sample], [sample], 1, 120)

    def test_rejects_earlier_divergence_or_wrong_player(self):
        for a, b, seat in ((["A", BACK], ["B", PRESS], 2), ([BACK], [PRESS], 1),
                            ([BACK], [PRESS.replace("123", "124")], 2), ([], [PRESS], 2)):
            with self.subTest(a=a, b=b, seat=seat), self.assertRaisesRegex(ValueError, "earlier difference"):
                probe.decision(a, b, seat, 125)

    def test_rejects_changed_forces(self):
        for field in ("n=5", "power=94", "foe=42"):
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "unequal forces"):
                probe.decision([BACK], [PRESS.replace(field, field + "1")], 2, 125)

    def test_requires_complete_unambiguous_roster(self):
        choice = probe.decision([BACK], [PRESS], 2, 125)
        row = dict(group="8", sent=7, members=7, at_ms=100, why="home", by_tile=0,
                   killed_value=90, lost_value=100)
        with patch.object(probe.parties, "measure", return_value=[row]):
            self.assertEqual(probe.column([], 2, 125, choice)["raw_trade"], -10)
        for change in (dict(group="9"), dict(at_ms=124), dict(members=6), dict(why="cutoff"), dict(by_tile=1)):
            with self.subTest(change=change), patch.object(probe.parties, "measure", return_value=[row | change]):
                with self.assertRaises(ValueError):
                    probe.column([], 2, 125, choice)


if __name__ == "__main__":
    unittest.main()
