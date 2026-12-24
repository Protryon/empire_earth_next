from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_walls as audit
from copper_structures_tests import loss


class Window(unittest.TestCase):
    def test_order_and_death_must_both_be_in_window(self):
        def death(at, sent):
            return dict(ms=at, worker=12, before_recall=None, site=None,
                        before_contact=dict(action="repair", a=345, ms=sent))
        trips = {(t, 12, 345): {} for t in (9, 10, 600010)}
        deaths = [death(21, 9), death(28, 10), death(29, 19), death(600010, 10)]
        events = [loss(9, "b_settlement", 43, 1), loss(10, "b_settlement", 43, 1),
                  loss(30, "b_settlement", 43, 1, built=0), loss(60, "b_gate_copper", 473, 1),
                  loss(600010, "b_settlement", 43, 1), "EE-GAME 630000 p2 sample end"]
        with patch.object(audit.walls, "dispatch", return_value=(trips, [], {}, {})), \
                patch.object(audit.walls, "casualties", return_value=deaths):
            r = audit.first_window(events, 2, 630000, 10)
        self.assertEqual((r["early_orders"], r["early_dead"], r["early_linked"], r["early_other"]), (1, 3, 1, 2))
        self.assertEqual((r["early_completed"], r["early_non_barriers"], r["span_ms"]), (2, 1, 600000))

    def test_short_follow_up(self):
        with patch.object(audit.walls, "dispatch", return_value=({}, [], {}, {})), \
                patch.object(audit.walls, "casualties", return_value=[]):
            self.assertEqual(audit.first_window(["EE-GAME 25 p2 sample end"], 2, 25, 15)["span_ms"], 10)
            with self.assertRaisesRegex(ValueError, "sample"):
                audit.first_window([], 2, 25, 15)


if __name__ == "__main__":
    unittest.main()
