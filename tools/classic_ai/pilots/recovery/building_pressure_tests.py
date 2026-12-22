"""Exercise construction and repair accounting using the Classic log format."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import building_pressure as pressure


def lines(*events):
    return [f"EE-AI {event} | f=0 w=0 s=0 g=0 i=0\n" for event in events]


def lost(t, site, x=10, y=10, *, owner=2, built=0, kind="b_hospital"):
    return f"{t} p1 cp building.lost id={site} unit={kind} built={built} x={x} y={y} last_owner={owner}"


DEATH = "p1 next next.death unit=citizen id=1 x=14 y=9 d=5 epoch=2 killer=2:spear:s hit=1000"
FIRE = "p1 next next.print classic_lua repair.fire worker=1 id=8 class=b_wall_bronze"
REPAIR = "repair n=1 a=8 b=0 ids=dd first=1 result=ok"


class Pressure(unittest.TestCase):
    def test_repair_observer_requires_a_receipt_and_matches_the_worker(self):
        offer = f"50 {FIRE} built=1 pos=4,5 from=1,1 enemy=archer"
        with self.assertRaisesRegex(ValueError, "not all observed"):
            pressure.measure(lines(offer), 1, offers={})
        data = {}
        pressure.measure(lines(offer, f"50 p1 next next.cmd {REPAIR}", f"1100 {DEATH}"), 1, offers=data)
        row = data[1, 50, 8]
        self.assertEqual((row["distance_squared"], row["death_ms"]), (25, 1100))

    def test_exempt_repairs_still_require_all_commands_and_opponent_events(self):
        original = lines(f"50 {FIRE}", f"50 p1 next next.cmd {REPAIR}", f"51 {FIRE}")
        pressure.check_exempt(original, original[1:2], 1)
        with self.assertRaises(ValueError):
            pressure.check_exempt(original, [], 1)
        with self.assertRaises(ValueError):
            pressure.check_exempt(original, original[1:2], 2)

    def test_radius_and_delay_use_the_order_time(self):
        def replay(t, x=13, owner=2, result="ok"):
            return pressure.measure(lines(
                lost(100, 6, owner=owner, built=1),
                f"{t} p1 next next.cmd build n=1 a=62 b=8 ids=dd first=1 result={result}",
                lost(95000, 7, x=13, y=14),  # too late to influence the order
                lost(100000, 8, x=x, y=14),
            ), 1)
        stats = replay(90100)
        for key in ("builds", "unfinished_builds", "repeat_lost", "repeat_unfinished", "repeat_support"):
            self.assertEqual(stats[key], 1, key)
        self.assertEqual(stats["unfinished"], 2)
        for data in (replay(100), replay(90101), replay(101, x=14), replay(101, owner=-1), replay(101, result="bad")):
            self.assertEqual(data["repeat_lost"], 0)

    def test_automatic_farms_and_completed_replacements_are_separate(self):
        events = lines(
            "10 p1 next next.cmd build n=1 a=62 b=8 ids=dd first=1 result=ok",
            lost(20, 8), lost(21, 9, kind="b_farm"), lost(22, 10, kind="b_robotic_farm"),
            "30 p1 next next.print classic_lua build.home worker=1 class=b_hospital pos=10,10",
            "30 p1 next next.cmd build n=1 a=62 b=11 ids=dd first=1 result=ok",
            lost(31, 11, built=1), lost(32, 12, owner=-1),
        )
        stats = pressure.measure(events, 1, end=31)
        self.assertEqual(stats["lost"], 4)
        self.assertEqual(stats["unfinished_farms"], 2)
        self.assertEqual(stats["unfinished_builds"], 1)
        self.assertEqual(stats["home_starts"], 1)
        self.assertEqual(stats["repeat_lost"], 1)
        self.assertEqual(stats["repeat_unfinished"], 0)
        self.assertEqual(pressure.measure(events, 1)["enemy_lost"], 4)
        self.assertEqual(pressure.measure(events, 2)["lost"], 0)

    def test_receipts_distinguish_new_and_existing_producers(self):
        stats = pressure.measure(lines(
            "10 p1 next next.cmd build n=1 a=54 b=8 ids=dd first=1 result=ok",
            "10 p1 next next.cmd build n=1 a=54 b=9 ids=dd first=2 result=ok",
            lost(20, 9, kind="b_archery_range"),
            "100 p1 next next.cmd train n=1 a=3018 b=1 ids=dd first=7 result=ok",
            "110 p1 next next.cmd train n=1 a=1074 b=1 ids=dd first=4 result=ok",
            "110 p1 next next.cmd train n=1 a=3018 b=1 ids=dd first=7 result=bad",
            "100000 p1 next next.cmd train n=2 a=3018 b=2 ids=dd first=8 result=ok",
            "110000 p1 next next.cmd train n=1 a=3018 b=1 ids=dd first=8 result=ok",
            "130000 p1 next next.cmd train n=1 a=2024 b=1 ids=dd first=10 result=ok",
            "140000 p1 next next.cmd train n=1 a=1077 b=1 ids=dd first=11 result=ok",
        ), 1, end=600100)
        self.assertEqual(stats["production_starts"], 2)
        self.assertEqual(stats["unfinished_production"], 1)
        self.assertEqual(stats["production_used"], 1)
        self.assertEqual(stats["producers"], 3)
        self.assertEqual(stats["producers_last_10m"], 2)
        self.assertEqual(stats["recruits"], 5)
        self.assertEqual(stats["recruits_last_10m"], 4)

    def test_exposure_requires_a_matching_placement(self):
        events = lines(
            "100 p1 next next.cmd build n=1 a=54 b=8 ids=dd first=1 result=ok",
            "100 p1 next next.print classic_lua build.site id=8 class=b_archery_range pos=4,2 worker=1 threat=40",
            "110 p1 next next.cmd build n=1 a=37 b=9 ids=dd first=2 result=ok",
            "110 p1 next next.print classic_lua build.site id=9 class=b_house pos=3,2 worker=2 threat=40",
            lost(150, 8, kind="b_archery_range"),
        )
        data = pressure.measure(events, 1)
        for name in ("tracked_sites", "exposed_sites", "unfinished_exposed"):
            self.assertEqual(data[name], 1)
        with self.assertRaises(ValueError):
            pressure.measure(events[1:], 1)
        with self.assertRaises(ValueError):
            pressure.measure([e.replace("worker=1", "worker=2") for e in events], 1)

    def test_repair_before_recall_and_strictly_earlier_hit(self):
        events = lines(
            "100 p2 combat hit source=77 victim=8 owner=1 x=10 y=2 hp=30",
            "10100 p2 combat hit source=77 victim=8 owner=1 x=10 y=2 hp=25",
            f"10100 {FIRE}", f"10100 p1 next next.cmd {REPAIR}",
            "12000 p1 next next.print classic_lua militia run citizens=1 soldiers=0 raiders=5",
            "12000 p1 next next.cmd move n=1 a=45 b=1 ids=aa first=1 result=ok",
            f"17000 {DEATH}",
        )
        stats = pressure.measure(events, 1)
        for key in ("after_repair", "repairs_after_hit", "after_hit_repair", "flagged_walls",
                    "after_flagged_repair", "after_flagged_wall", "recent_repair", "after_flag"):
            self.assertEqual(stats[key], 1, key)
        # Only the observer knows the building type if the wall survives.
        self.assertEqual(stats["after_wall_repair"], 0)
        stats = pressure.measure(events[1:], 1)
        self.assertEqual(stats["repairs_after_hit"], 0)
        self.assertEqual(stats["after_hit_repair"], 0)

    def test_count_reassigned_worker_once_and_only_after_new_order(self):
        orders = lines(f"100 {FIRE}", f"101 {FIRE}",
                       "120 p1 next next.cmd gather n=1 a=2 b=0 ids=dd first=1 result=ok")
        stats = pressure.measure(orders + lines(f"61101 {DEATH}"), 1)
        self.assertEqual(stats["repair_flags"], 2)
        self.assertEqual(stats["flagged_repairs"], 0)
        self.assertEqual(stats["gather_after_flag"], 1)
        self.assertEqual(pressure.measure(orders + lines(f"61102 {DEATH}"), 1)["after_flag"], 0)
        self.assertEqual(pressure.measure(orders[2:] + lines(f"200 {FIRE}", f"5000 {DEATH}"), 1)["after_flag"], 0)

    def test_first_change_requires_the_same_worker_and_target(self):
        previous = [(100, REPAIR)]
        offer = dict(worker="1", id="8")
        other = REPAIR.replace("a=8", "a=10")
        self.assertEqual(pressure.verify_repair(previous, [], 100, offer), "withheld")
        self.assertEqual(pressure.verify_repair(previous, [(100, other)], 100, offer), "redirected")
        for cmds in (previous, [(100, other), *previous], [(99, other)]):
            with self.assertRaises(ValueError):
                pressure.verify_repair(previous, cmds, 100, offer)
        with self.assertRaises(ValueError):
            pressure.verify_repair(previous, [], 100, dict(worker="2", id="8"))

    def test_relief_report_and_trigger_identity(self):
        text = "10 p1 - next.print classic_lua militia.relief id=3 first=9 picked=4"
        watch = lines(f"{text} sent=0 result=watch")
        trial = lines(f"{text} sent=3 result=ok")
        self.assertEqual(list(pressure.triggers(watch, 1)), list(pressure.triggers(trial, 1)))
        self.assertEqual(pressure.measure(trial, 1)["sent"], 3)
        self.assertEqual(pressure.measure(watch, 1)["sent"], 0)


if __name__ == "__main__":
    unittest.main()
