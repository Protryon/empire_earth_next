"""Exercise farm reconstruction at a recorded demand update."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from field_orders import assignment_report, field_report, locations
from worker_orders_tests import command, event, hit


def loss(ms, patch, x, y, seat=1):
    return event(ms, f"cp building.lost unit=b_farm id={patch} x={x} y={y} built=1 hp=7", seat)


def run(ms, n=1, seat=1):
    return event(ms, f"- next.print classic_lua militia run citizens={n} soldiers=0", seat)


def screen(ms, seat=1):
    return event(ms, "- next.print classic_lua militia.screen sent=1 at=3,4 raiders=7", seat)


class FieldTests(unittest.TestCase):
    def test_direct_zone_needs_no_retreat_and_retains_recall_radius(self):
        rows = [
            screen(10), run(10),
            event(10, "- next.print classic_lua militia.zone at=3,4 source=militia flee=4"),
            event(10, "- next.print classic_lua militia.evacuate at=3,4 workers=1"),
            event(11, "- next.print classic_lua militia.zone at=6,8 source=naval flee=8"),
            event(11, "- next.print classic_lua militia.zone at=6,8 source=militia flee=4"),
            event(12, "- next.print classic_lua militia.zone at=6,8 source=raid flee=8", 2),
        ]
        sites, _ = locations(rows, 1, 12, [(0, 0)])
        self.assertEqual(sites["0,0"]["known_zones"], [
            dict(ms=10, x=3, y=4, source="militia", flee=4),
            dict(ms=11, x=6, y=8, source="naval", flee=8),
        ])

    def test_custom_sites_count_each_retreat_once_and_keep_overlapping_zones(self):
        def evacuation(t):
            return event(t, "- next.print classic_lua militia.evacuate at=60,31 workers=3")

        rows = [
            event(5, "- next.print classic_lua militia.focus at=58,29 nearby=20 pulled=0"), run(5, 0),
            event(9, "- next.print classic_lua militia.focus at=60,31 nearby=22 pulled=3"), run(9, 3),
            evacuation(9), evacuation(15), loss(25, 84, 62, 31),
        ]
        sites, _ = locations(rows, 1, 21, [(66, 23), (67, 23)])
        self.assertEqual(set(sites), {"66,23", "67,23"})
        self.assertEqual([z["ms"] for z in sites["66,23"]["known_zones"]], [5, 9, 15])
        self.assertEqual(sites["67,23"]["known_zones"], [])

    def test_switches_require_an_immediate_new_plot_and_known_farm_ids(self):
        start = "next next.print classic_lua build.start b_farm"
        rows = [
            command(5, "repair", 1, 80), event(5, start),
            command(6, "repair", 2, 80), event(6, start),
            command(7, "repair", 3, 81, result="refused"), event(7, start),
            command(8, "gather", 4, 80), command(10, "stop", 4, 0), command(10, "gather", 4, 82),
            command(15, "stop", 4, 0), command(15, "gather", 4, 82),
            command(16, "stop", 4, 0), command(16, "gather", 4, 81),
            command(18, "gather", 4, 80), command(25, "stop", 4, 0), command(26, "gather", 4, 82),
            loss(100, 82, 15, 15),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "game.log"
            path.write_text("\n".join(rows))
            report = assignment_report(path, 1)
        self.assertEqual(report["known_fields"], 2)
        self.assertEqual(report["repeated_orders"], {80: 2})
        self.assertEqual(report["switches"], [dict(worker=4, start=8, end=10, elapsed_ms=2, old=80, new=82)])

    def test_classic_finds_surviving_plots_without_looking_past_the_cutoff(self):
        first, second = (1 << 24) + 54, (1 << 24) + 55
        rows = [
            command(2, "gather", 1, 123), command(3, "gather", 2, (2 << 24) + 1),
            command(4, "gather", 3, first - 1, result="refused"),
            command(5, "gather", 4, first), command(6, "stop", 4, 0), command(6, "gather", 4, second),
            command(9, "stop", 4, 0), command(9, "gather", 4, first), loss(10, first, 10, 10),
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "game.log"
            path.write_text("\n".join(rows))
            with self.assertRaises(ValueError):
                assignment_report(path, 2, classic_targets=True)
            stone = assignment_report(path, 1, classic_targets=True, through_ms=4)
            short = assignment_report(path, 1, classic_targets=True, through_ms=6)
            full = assignment_report(path, 1, classic_targets=True)
            known = assignment_report(path, 1)
        self.assertEqual((stone["inferred_fields"], stone["gathers"], stone["switches"]), (0, 0, []))
        self.assertEqual((short["inferred_fields"], short["gathers"], len(short["switches"])), (2, 2, 1))
        self.assertEqual((full["inferred_fields"], full["gathers"], len(full["switches"])), (1, 3, 2))
        self.assertEqual((known["known_fields"], known["gathers"], known["switches"]), (1, 2, []))

    def test_only_identifiable_recent_withdrawals_mark_zones(self):
        rows = [
            screen(9), run(9), hit(9, 2),
            screen(10), event(10, "- next.print classic_lua militia.focus at=3,4 nearby=22 pulled=1"), run(10),
            screen(11), run(11, 0), screen(12), run(13), screen(14, 2), run(14),
            hit(30010, 9), hit(30011, 9), screen(30011), run(30011),
            loss(30010, 4, 3, 4), loss(30011, 5, 3, 4, 2), loss(31000, 6, 9, 12), loss(31000, 7, 10, 12),
        ]
        plots, census = locations(rows, 1, 30010)
        self.assertIsNone(census)
        self.assertEqual(set(plots), {6, 7})
        self.assertEqual(plots[6]["known_zones"], [dict(ms=10, x=3, y=4)])
        self.assertEqual(plots[6]["nearby_hits"], 1)
        self.assertEqual(plots[7]["known_zones"], [])
        self.assertEqual(plots[7]["nearby_hits"], 0)

    def test_capture_gatherers_at_update_but_count_queue_traffic_for_whole_log(self):
        rows = [
            "EE-GAME 99 p1 fields granaries=1 built=1 unfinished=0 staffed=1",
            command(99, "gather", 1, 88), command(100, "stop", 1, 0), command(100, "gather", 2, 88),
            command(102, "repair", 1, 88), event(102, "next next.print classic_lua build.start b_farm"),
            run(106), command(106, "move", 1, 14), loss(150, 88, 9, 4),
            "EE-GAME 150 p1 fields granaries=1 built=0 unfinished=0 staffed=0",
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "game.log"
            path.write_text("\n".join(rows))
            report = field_report(path, 1, 100)
            with self.assertRaisesRegex(ValueError, "no farm coordinates"):
                field_report(path, 1, 150)
        self.assertEqual(report["census"]["ms"], 99)
        plot = report["later_losses"][88]
        self.assertEqual(plot["gather_orders_at_ms"], [2])
        self.assertEqual(plot["queue_orders_all_game"], 1)
        self.assertEqual(plot["after_order"], {"militia": 1})


if __name__ == "__main__":
    unittest.main()
