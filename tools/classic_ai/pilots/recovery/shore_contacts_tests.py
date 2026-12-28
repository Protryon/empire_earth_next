"""Check the death, command and impact clocks used for the shoreline study."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import shore_contacts as audit


def record(ms, seat, body):
    return f"EE-AI {ms} p{seat} {body} | f=10 w=100"


def hit(ms, uid, source=12, hp=9):
    return record(ms, 1, f"combat hit source={source} victim={uid} owner=2 x=1 y=2 hp={hp}")


def death(ms, uid, job="wood", kind="s07_renaissance_galleon"):
    return record(ms, 2, f"next next.death unit=citizen id={uid} killer=1:{kind}:n doing={job}")


class ShoreContacts(unittest.TestCase):
    def test_hits_at_same_time_are_not_an_earlier_warning(self):
        events = [hit(4, 42), hit(5, 43), hit(30005, 42), hit(30005, 42), death(30005, 42),
                  hit(30005, 43), death(30005, 43), hit(30005, 44, 13, 65), death(30005, 44)]
        r = audit.contacts(events, 2, 30006)
        self.assertEqual((r["naval_cutters"], r["matched"], r["prior_hit"]), (3, 3, 1))
        self.assertEqual((r["largest_burst"], r["shared_burst"], r["lethal_65"]), (2, 2, 1))

    def test_only_an_accepted_single_gather_counts(self):
        def cmd(ms, uid, n, code):
            return record(ms, 2, f"next next.cmd gather n={n} first={uid} result={code}")
        events = [cmd(3, 42, 1, "ok"), cmd(4, 43, 1, "ok"), cmd(9, 42, 1, "failed"),
                  cmd(15, 44, 2, "ok")] + [death(90004, i) for i in (42, 43, 44)]
        r = audit.contacts(events, 2, 90005)
        self.assertEqual((r["gather_known"], r["gather_recent"], r["matched"]), (2, 1, 0))

    def test_removed_worker_can_retain_a_ship_as_the_last_attacker(self):
        event = death(40, 44).replace("id=44", "id=44 x=-10000 y=-10000")
        r = audit.contacts([hit(10, 44), event], 2, 100)
        self.assertEqual(r.pop("off_map"), 1)
        self.assertFalse(any(r.values()))

    def test_killer_job_and_end(self):
        events = [death(20, 42, "food"), death(30, 43, kind="inf04_phalanx"),
                  hit(40, 44), death(40, 44)]
        r = audit.contacts(events, 2, 40)
        self.assertEqual((r["workers"], r["cutters"], r["naval"], r["naval_cutters"]), (2, 1, 1, 0))
        self.assertFalse(any(audit.contacts(events, 1, 50).values()))
        with self.assertRaises(ValueError):
            audit.contacts(events + [death(41, 44)], 2, 50)


if __name__ == "__main__":
    unittest.main()
