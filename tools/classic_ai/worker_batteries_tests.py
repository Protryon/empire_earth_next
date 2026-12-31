"""Check alarm attribution and the return-fire windows without running the game."""

from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_batteries as battery


def note(t=20, gun=91):
    return f"EE-AI {t} p1 next next.print classic_lua siege.worker target={gun} at=50,50 from=51,59"


def order(t=20, gun=91):
    return [f"EE-AI {t} p1 next next.cmd attack n=2 a={gun} b=0 first=61 ids=ab result=ok",
            f"EE-AI {t} p1 next next.print classic_lua siege.respond target={gun} type=gun sent=2 cavalry=1"]


def shot(t=19, gun=91, citizen=70):
    return f"EE-AI {t} p2 combat hit source={gun} victim={citizen} owner=1 x=50 y=50 hp=60"


def death(t, unit=70, x=50, kind="gun_siege06_trebuchet"):
    return f"EE-AI {t} p1 next next.death unit=citizen id={unit} x={x} y=50 d=20 killer=2:{kind}:s"


class BatteryTests(unittest.TestCase):
    def test_first_dispatch_and_later_command_are_distinct(self):
        first = "EE-AI 20 p1 next next.print classic_lua dispatch.relief id=6 n=14 at=50,50 foe=91 phase=wait"
        other = first.replace("p1 ", "p2 ").replace("id=6", "id=2")
        later = first.replace("20 ", "450 ").replace("id=6", "id=5")
        old = [shot(), shot(40, citizen=71), death(40, 71, 60, "inf04_phalanx")]
        new = [shot(), other, note(), first, later, shot(85, 94, 77), death(85, 77, 61)]
        event, rows = battery.compare(old, new, 1, stop=60_020, change=63, relief=True)
        self.assertEqual((event["group"], event["start_ms"], event["delay_ms"], event["victim"]),
                         (6, 20, 43, 70))
        self.assertEqual([r["minutes"] for r in rows], [1, "end"] * 2)
        self.assertEqual([(r["deaths"], r["nearby_deaths"], r["source_deaths"]) for r in rows[::2]],
                         [(1, 1, 1), (1, 0, 0)])

    def test_dispatch_without_matching_hit_is_reported_without_losses(self):
        source = "EE-AI 20 p1 next next.print classic_lua dispatch.relief id=6 n=14 at=50,50 foe=91 phase=task"
        event, rows = battery.compare([shot(citizen=77)], [shot(), source], 1, stop=50, relief=True)
        self.assertEqual((event["shared_hit"], event["delay_ms"], rows), (0, None, []))
        self.assertEqual(battery.compare([], [source], 2, stop=50, relief=True), (None, []))
        self.assertEqual(battery.compare([], [source], 1, stop=19, relief=True), (None, []))

    def test_original_shot_and_return_hit(self):
        start = [shot(), death(19)]
        old = start + [shot(40, citizen=71), death(40, 71)]
        new = start + [note(), *order(), "EE-AI 25 p1 combat hit source=61 victim=91 owner=2 x=51 y=59 hp=3",
                       shot(50, 96, 77), death(50, 77, 61, "arch05_cross_bow")]
        event, rows = battery.compare(old, new, 1, stop=400000, change=20)
        self.assertEqual((event["direct"], event["victim"], event["immediate"]), (1, 70, 2))
        prev, curr = [r for r in rows if r["minutes"] == 5]
        self.assertEqual((prev["deaths"], prev["nearby_deaths"], prev["siege_deaths"], prev["gun_deaths"]), (1, 1, 1, 1))
        self.assertEqual((curr["deaths"], curr["nearby_deaths"], curr["siege_deaths"], curr["gun_deaths"]), (1, 0, 0, 0))
        self.assertIsNone(prev["reply_ms"])
        self.assertEqual(curr["reply_ms"], 5)

    def test_event_without_direct_order(self):
        event, rows = battery.compare([shot()], [shot(), note()], 1, stop=80000, change=None)
        self.assertEqual((event["reports"], event["direct"], event["shared_hit"]), (1, 0, 1))
        self.assertEqual([x["minutes"] for x in rows if x["policy"] == "previous"], [1, "end"])
        event, _ = battery.compare([shot()], [shot(), note(), *order(gun=99)], 1, stop=200, change=20)
        self.assertFalse(event["direct"])

    def test_same_attacker_and_victim_required(self):
        for control in (shot(gun=93), shot(t=18), shot(citizen=71)):
            event, rows = battery.compare([control], [shot(), note(), *order()], 1, stop=80, change=20)
            self.assertEqual((event["direct"], event["shared_hit"], rows), (1, 0, []))

    def test_first_changed_order_can_be_later(self):
        trace = [shot(), note(), shot(150, gun=92), note(153, 92), *order(300, 92)]
        event, _ = battery.compare(trace[:3], trace, 1, stop=600, change=300)
        self.assertEqual((event["ms"], event["start_ms"], event["gun"], event["direct"]), (153, 300, 92, 1))
        self.assertEqual((event["first_ms"], event["reports"], event["immediate_reports"]), (20, 2, 0))
        event, _ = battery.compare(trace, [*trace, *order(30000)], 1, stop=60000, change=30000)
        self.assertFalse(event["direct"])

    def test_exclude_off_map_and_no_credit_for_ambiguous_hit(self):
        old = [shot(), death(50, 71, -10000).replace("y=50", "y=-10000")]
        new = [shot(), note(), *order(), shot(100, citizen=72), shot(100, 92, 72), death(100, 72)]
        _, (prev, curr) = battery.compare(old, new, 1, stop=120, change=20)
        self.assertEqual((prev["deaths"], curr["deaths"], curr["unmatched"], curr["gun_deaths"]), (0, 1, 1, 0))

    def test_missing_observation(self):
        self.assertEqual(battery.compare([], [note(250)], 1, stop=249), (None, []))
        self.assertEqual(battery.compare([], [note(30)], 2, stop=249), (None, []))


if __name__ == "__main__":
    unittest.main()
