"""The first helper, gun and wall must match the accepted order in the same paired fight."""
import sys
from pathlib import Path
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_assist as wall


def notice(t, what):
    return f"EE-AI {t} p1 next next.print classic_lua fort.{what}"


VOLLEY = notice(1100, "volley group=6 target=5 gun=12 guns=1 type=b_wall_bronze at=20,10")
MOVE = "EE-AI 1300 p1 next next.cmd attack n=3 a=5 first=14 result=ok"
HELP = notice(1300, "assist gun=12 n=3 target=5 first=14")
A = dict(policy="a", seat=1, seed=8, offset=1, sample_ms=8000)
B = dict(A, policy="b", order_ms=1300, tick_ms=1301)


def compare(trial, test=B):
    with patch.object(wall.siege, "source", side_effect=([VOLLEY], trial)):
        return list(wall.study([A, test], []))


class Assistance(unittest.TestCase):
    def test_only_the_member_field_can_change(self):
        log = [VOLLEY, MOVE, HELP + " | f=8"]
        other = [VOLLEY, MOVE, HELP + " members=14,15,16 | f=8"]
        self.assertEqual(wall.observe(log, other, 1), (3, ["14", "15", "16"]))
        for bad in (other[:-1], other + ["extra"], other[1:],
                    [VOLLEY, MOVE, other[2].replace("f=8", "f=9")],
                    *([VOLLEY, MOVE, other[2].replace("14,15,16", ids)]
                      for ids in ("15,14,16", "14,15", "14,15,15", "14,12,15"))):
            with self.assertRaises(ValueError):
                wall.observe(log, bad, 1)

    def test_other_tower_deaths_are_separate_from_the_crew(self):
        events = ["EE-AI 109 p1 cp unit.death unit=soldier id=16 killer=2:b_guard_tower_a:t",
                  "EE-AI 700 p1 combat hit source=15 victim=5 owner=2 hp=20",
                  "EE-AI 710 p1 combat hit source=12 victim=5 owner=2 hp=90",
                  "EE-AI 810 p1 cp unit.death unit=soldier id=15 killer=2:b_guard_tower_a:t x=8 y=10 last=8",
                  "EE-AI 815 p2 cp building.lost unit=b_wall_bronze id=5",
                  "EE-AI 820 p1 cp unit.death unit=soldier id=19 killer=2:b_guard_tower_a:t x=7 y=10 last=8",
                  "EE-AI 360500 p1 cp unit.death unit=soldier id=14 killer=2:b_guard_tower_a:t x=4 y=5"]
        got = wall.helpers(events, 1, dict(ms=500, target="5", spot="20,10"), dict(members="14,15"), 370000)
        self.assertEqual((got["first_losses"], got["within_12"], got["after_90"]), (1, 1, 1))
        self.assertEqual((got["peak_tower"], got["peak_losses"]), ("8", 2))
        self.assertEqual((got["fired"], got["crew_damage"], got["crew_dead"]), (1, 20, 2))
        self.assertEqual((got["crew_early"], got["crew_tower"], got["all_early"], got["all_towers"]),
                         (1, 2, 2, 3))

    def test_follow_gun_and_helper_not_later_assignment(self):
        stream = [VOLLEY, MOVE, HELP,
                  "EE-AI 1301 p1 combat hit source=12 victim=5 owner=2 hp=25",
                  "EE-AI 1302 p1 combat hit source=14 victim=5 owner=2 hp=7",
                  "EE-AI 1303 p1 combat hit source=13 victim=5 owner=2 hp=11",
                  "EE-AI 1304 p1 combat hit source=14 victim=9 owner=2 hp=30",
                  "EE-AI 1305 p2 cp building.lost unit=b_wall_bronze id=5 last=13",
                  notice(1310, "passage target=5 group=9"),
                  notice(1320, "passage target=5 group=6"),
                  "EE-AI 1700 p1 cp unit.death id=14 killer=2:archer:s",
                  "EE-AI 8000 p1 cp unit.death id=12 killer=2:archer:s"]
        base, trial = compare(stream)
        self.assertEqual((base["gun_damage"], base["helper_damage"], base["wall_lost"]), (0, 0, None))
        self.assertEqual((trial["total_damage"], trial["gun_damage"], trial["helper_damage"]), (43, 25, 7))
        self.assertEqual((trial["wall_lost"], trial["passage"], trial["helper_lost"], trial["gun_lost"]),
                         (1305, 1320, 1700, None))

    def test_only_an_accepted_first_order_can_start_a_pair(self):
        for lines in ([VOLLEY, MOVE.replace("ok", "refused"), HELP],
                      [VOLLEY.replace("guns=1", "guns=2"), MOVE, HELP], [MOVE, HELP],
                      [VOLLEY, MOVE, HELP.replace("14", "16")], [VOLLEY],
                      ["EE-AI 90 p1 cp unit.death id=14 killer=2:archer:s", VOLLEY, MOVE, HELP]):
            with self.assertRaises(ValueError):
                compare(lines)
        with self.assertRaisesRegex(ValueError, "first changed"):
            compare([VOLLEY, MOVE, HELP], dict(B, opponent_ms=1240))
        self.assertFalse(compare([VOLLEY], dict(A, policy="b")))


if __name__ == "__main__":
    unittest.main()
