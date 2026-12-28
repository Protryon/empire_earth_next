from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from guard_orders import counts


def order(verb, ms=3, seat=2, n=8, ids="0abbad20", first=3, result="ok"):
    return (f"EE-AI {ms} p{seat} next next.cmd {verb} n={n} a=172 b=6 "
            f"ids={ids} first={first} result={result} reason=none | f=0")


class GuardOrders(unittest.TestCase):
    def test_one_move_can_replace_a_batch(self):
        rows = [order("attack"), order("attack", first=5),
                order("move", result="no"), order("move"), order("move"),
                order("move", first=5, n=9, ids="2b778821")]
        got = counts(rows, 2, 5)
        self.assertEqual((got["attacks"], got["moves"], got["matches"], got["overlaps"]), (2, 3, 1, 1))
        self.assertEqual((got["first_ms"], got["largest"], got["ordered_soldiers"]), (3, 8, 8))

    def test_only_accepted_same_tick_and_seat(self):
        for rows in ([order("move"), order("attack")],
                     [order("attack", seat=1), order("move")],
                     [order("attack"), order("move", ms=4)],
                     [order("attack"), order("move", first=1)],
                     [order("attack", result="no"), order("move")],
                     [order("attack", ms=5), order("move", ms=5)]):
            got = counts(rows, 2, 5)
            self.assertEqual((got["first_ms"], got["matches"], got["overlaps"]), (None, 0, 0))

    def test_distinguish_replacements_from_logged_approaches(self):
        prefix = "EE-AI 3 p2 next next.print classic_lua guard."
        rows = [order("attack"), prefix + "screen id=3", order("move", ids="00cc9911"),
                prefix + "close id=1", order("move")]
        got = counts(rows, 2, 5)
        self.assertEqual((got["matches"], got["overlaps"], got["approaches"], got["screen_logs"]),
                         (0, 1, 1, 1))


if __name__ == "__main__":
    unittest.main()
