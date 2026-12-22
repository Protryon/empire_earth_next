import sys
from pathlib import Path
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ship_orders


def command(ms, t, qty=1, result="ok"):
    return f"EE-AI {ms} p2 next next.cmd train n={qty} a={t} b={qty} first=90 result={result}"


def note(ms, line):
    return f"EE-AI {ms} p2 next next.print classic_lua {line} | f=1 w=0 s=0 g=0 i=0"


def queue(ms, n):
    return note(ms, f"demand.queue kind=units epoch=2 idx=1 class=s03_copper_frigate n={n} cost=0/125/0/0/125")


class ShipOrdersTests(unittest.TestCase):
    def test_first_task_after_this_groups_creation(self):
        events = [note(90, "army.task id=6 mission=3 sea at=5,5 units=3 navy"),
                  note(100, "army.attack id=2 held=0 slots=8 navy"),
                  note(102, "army.counter id=5 held=4 slots=2 navy"),
                  note(104, "army.counter id=6 held=0 slots=20"),
                  note(180100, "army.task id=2 mission=2 sea at=5,5 units=3 navy"),
                  note(180101, "army.task id=2 mission=2 sea at=4,5 units=2 navy"),
                  note(180103, "army.task id=5 mission=3 sea at=5,6 units=1 navy")]
        stats = ship_orders.measure(events, 2, 180103)
        self.assertEqual((stats["groups"], stats["slots"], stats["max_group"]), (2, 10, 8))
        self.assertEqual((stats["attack_slots"], stats["counter_slots"]), (8, 2))
        self.assertEqual((stats["first_tasks"], stats["within_three"], stats["on_task"]), (2, 1, 4))
        self.assertEqual(stats["wait_ms"], 360001)
        self.assertIsNone(stats["requests"])

    def test_peak_is_one_sample_and_active_seat(self):
        events = [command(100, 3041), queue(200, 4), note(200, "demand t3=0/540/0/0/500"),
                  queue(220, 4), note(220, "demand t3=0/500/0/0/500"),
                  command(222, 3041, 2), command(223, 3041, result="blocked"),
                  command(224, 3041).replace(" p2 ", " p1 "), command(225, 1074), command(226, 3041)]
        stats = ship_orders.measure(events, 2, 225)
        self.assertEqual((stats["training"], stats["later_training"]), (3, 2))
        self.assertEqual((stats["samples"], stats["requests"], stats["peak_ms"]), (2, 4, 200))
        self.assertEqual((stats["wood"], stats["wood_at_peak"], stats["iron"]), (500, 540, 500))
        self.assertNotIn("s03_copper_transport", ship_orders.warships())
        self.assertNotIn("s02_fishing_boat_stone", ship_orders.warships())

    def test_demand_snapshot_needs_matching_event(self):
        with self.assertRaises(ValueError):
            ship_orders.measure([queue(100, 32)], 2, None)

    def test_checks_count_one_per_request_even_for_a_batch(self):
        fields = "hull.check class=s03_copper_galley n=64 ready=0 legal=1 why="
        data = [note(102, fields + "wood").replace(" p2 ", " p1 "), note(105, fields + "both"),
                note(106, fields.replace("ready=0", "ready=2") + "try"),
                note(106, "hull.reject class=s03_copper_galley made=0 code=blocked"),
                note(107, fields + "iron")]
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            (folder / "game.log").write_text("\n".join(data))
            stats = ship_orders.purchases(folder, 2, 106)
        self.assertEqual((stats["first_ms"], stats["eligible_ms"]), (105, 106))
        self.assertEqual((stats["checks"], stats["both"], stats["try"], stats["rejected"]), (2, 1, 1, 1))
        self.assertEqual((stats["wood"], stats["iron"], stats["no_producer"]), (0, 0, 1))


if __name__ == "__main__":
    unittest.main()
