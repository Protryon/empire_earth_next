"""A reserve order is evidence only for the soldiers accepted by the engine."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import reserve_pursuit as pursuit


def log(ms, event, seat=2):
    return f"EE-AI {ms} p{seat} {event} | f=10"


def send(ms, *ids, offset=1):
    group = ",".join(map(str, ids))
    return log(ms, f"next next.print classic_lua reserve.attack id=3 target=77 size=3 offset={offset} ids={group}")


def receipt(ms, ids=(15, 16, 17), code="ok"):
    digest = pursuit.cover.retreat_audit.fingerprint(ids)
    return log(ms, f"next next.cmd attack n={len(ids)} a=77 b=0 ids={digest} first={ids[0]} result={code}")


def death(ms, unit, seat=2, killer=1, x=7):
    return log(ms, f"cp unit.death id={unit} goal=attack x={x} y=8 killer={killer}:inf08_musketeer:s", seat)


class Orders(unittest.TestCase):
    def test_join_chunks_and_count_only_accepted_orders(self):
        parts = [send(5, 15, 16), send(5, 17, offset=3)]
        self.assertEqual(list(pursuit.attacks(parts + [receipt(5, code="no")], 2, 10)), [])
        lines = parts + [receipt(5), send(11, 19)]
        self.assertEqual(list(pursuit.attacks(lines, 1, 10)), [])
        (stamp, fields, roster), = pursuit.attacks(lines, 2, 10)
        self.assertEqual((stamp, fields["target"], roster), (5, "77", {"15", "16", "17"}))

    def test_refuse_a_partial_or_reordered_selection(self):
        for lines in ([send(5, 15), receipt(5)],
                      [send(5, 15, 16, 17)],
                      [send(5, 15), send(6, 16, 17, offset=2), receipt(6)],
                      [send(5, 15, 16), send(5, 17, offset=2), receipt(5)],
                      [send(5, 15, 17, 16), receipt(5)],
                      [send(5, 15, 16, 17), receipt(6)],
                      [send(5, 15, 16, 17), receipt(5).replace("a=77", "a=9")],
                      [send(5, 15, 16, 15), receipt(5, ids=(15, 16, 15))]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(pursuit.attacks(lines, 2, 10))

    def test_use_most_recent_completed_raid_and_track_swaps(self):
        lines = [log(1, "next next.print classic_lua party.sent id=3 n=2 phase=4 members=10,11"),
                 log(1, "next next.print classic_lua army.raid sent=2 enemy=1"),
                 log(2, "next next.print classic_lua army.raid done sent=2 back=2 why=home"),
                 log(4, "next next.print classic_lua party.sent id=4 n=2 phase=4 members=11,12"),
                 log(4, "next next.print classic_lua army.raid sent=2 enemy=1"),
                 log(6, "next next.print classic_lua army.raid done sent=2 back=2 why=home"),
                 log(7, "next next.print classic_lua army.swap old=11 new=21")]
        with self.assertRaisesRegex(ValueError, "completed raid"):
            pursuit.last_party(lines, 2, 5)
        last, ids = pursuit.last_party(lines, 2, 8)
        self.assertEqual((last["group"], ids), ("4", {"21", "12"}))

    def test_follow_replacements_and_check_the_killer(self):
        lines = [death(1, 2), death(2, 3, seat=1), death(3, 11),
                 log(5, "next next.print classic_lua army.swap old=2 new=12"),
                 death(7, 12), death(8, 12), death(9, 3, killer=2), death(10, 4, x=-1),
                 death(10, 5).replace("goal=attack", "goal=move"), death(11, 6)]
        result = pursuit.losses(lines, 2, 2, 10, {"2", "3", "4", "5", "6"}, {"2", "4"})
        self.assertEqual(result, dict(dead=2, raid_dead=1, attacking_dead=1))


if __name__ == "__main__":
    unittest.main()
