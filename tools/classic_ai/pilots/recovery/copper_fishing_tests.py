"""Checks for the Stone fishing observer, paid orders and boat deliveries."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fishing as fishing


def note(t, body, seat=2):
    return f"EE-AI {t} p{seat} next next.print classic_lua {body} | f=0"


def train(t, accepted=1, state="ok"):
    return f"EE-AI {t} p2 next next.cmd train n=1 a=2000 b={accepted} ids=ba first=21 result={state} reason=none |"


def drop(t, boat, cls=108):
    return f"EE-AI {t} p2 - deposit unit={boat} cls={cls} res=2 carried=20 amount=20 bonus=0.0 store=21 |"


SHORE = "scout.shore town=61,87 want=0 boats=5:gather:209/6:move:-1 docks=21:7,4/23:80,57 fish=208:77,55:320/209:86,63:300"
Q = "dock.queue id=21 queue=2 training=true requested=false"


class Fishing(unittest.TestCase):
    def test_observer(self):
        rows = [note(1, SHORE, 1), note(1, Q, 1), note(2, SHORE.replace("want=0", "want=2")),
                note(3, SHORE.replace("gather", "idle")), note(4, SHORE),
                note(5, Q), note(6, Q.replace("training=true", "training=false")), note(7, Q.replace("=2 ", "=4 "))]
        record = fishing.coast(rows, 2)
        self.assertEqual((record["snapshots"], record["no_demand"], record["active_outside"]), (3, 2, 1))
        self.assertEqual((record["first_outside_ms"], record["patch"], record["dock"]), (4, 209, 23))
        self.assertEqual((record["town_d2"], record["dock_d2"]), (1201, 72))
        self.assertEqual((record["first_queued_ms"], record["last_queued_ms"], record["peak_queue"],
                          record["queued_samples"]), (5, 7, 4, 2))

    def test_needs_active_nonempty_fish_beyond_town_reachable_from_dock(self):
        for change in ["fish=", "boats=", "docks="]:
            self.assertIsNone(fishing.site(fishing.SHORE.search(note(1, SHORE.replace(
                change+SHORE.split(change)[1].split(" ")[0], change)))))
        for before, after in [("63:300", "63:0"), ("80,57", "1,1"), ("61,87", "56,63"), ("gather", "move")]:
            self.assertEqual(fishing.coast([note(4, SHORE.replace(before, after))], 2)["active_outside"], 0)

    def test_actual_paid_boats_and_distinct_workers(self):
        lines = [train(1, 0, "fail"), train(5), train(7).replace("2000", "2001"),
                 note(9, "dock.active have=1 want=3"), train(11), train(11),
                 drop(20, 1), drop(21, 3, 480), drop(22, 1), drop(1_800_001, 2, 211),
                 "EE-AI 2000000 p2 cp unit.death unit=boat_fishing_boat_a x=5 y=8 |", train(3_000_000)]
        r = fishing.fleet(lines, 2, 2_700_000)
        self.assertEqual((r["asked_ms"], r["have"], r["want"]), (9, 1, 3))
        self.assertEqual((r["first_paid_ms"], r["second_paid_ms"], r["paid"], r["lost_boats"]), (5, 11, 3, 1))
        self.assertEqual((r["fish_30"], r["fish_workers_30"]), (40, 1))
        self.assertEqual((r["fish_45"], r["fish_workers_45"]), (60, 2))
        self.assertIsNone(r["fish_60"])

    def test_bad_receipts_fail(self):
        for msg in ("dock.queue short", "scout.shore invalid"):
            with self.assertRaises(ValueError):
                fishing.coast([note(1, msg)], 2)
        for line in [train(1, 0), train(1).split(" ids")[0], drop(1, 5).replace("res=2", "res=3"),
                     note(4, "dock.active have=3 want=3"), note(4, "dock.active have=1 want=12")]:
            with self.assertRaises(ValueError):
                fishing.fleet([line], 2, 400)


if __name__ == "__main__":
    unittest.main()
