import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals


def receipt(t, building):
    return f"EE-AI {t} p1 next next.cmd train n=1 a=1074 first={building} result=ok"


def center(t, building, safe):
    return f"EE-AI {t} p1 next next.print classic_lua labor.center building={building} risk=1 safe={safe}"


def arrival(t, worker, near=0):
    return f"EE-AI {t} p1 next next.print classic_lua labor.arrival worker={worker} at=5,6 risk={near} recent=0"


class Arrivals(unittest.TestCase):
    def test_watch_new_workers_independently_of_paid_queues(self):
        rows = [
            "EE-AI 1 p1 - deposit unit=14 amount=50",
            receipt(2, 51), center(2, 51, 1), receipt(3, 52), center(3, 52, 0),
            arrival(4, 10), arrival(5, 11, 1), arrival(6, 12), arrival(7, 13),
            "EE-AI 30 p2 - deposit unit=11 amount=15",
            "EE-AI 40 p1 - deposit unit=11 amount=0",
            "EE-AI 50 p1 next next.death unit=citizen id=11 x=1 y=1",
            "EE-AI 60 p1 next next.death unit=citizen id=12 x=-10000 y=-10000",
            "EE-AI 100 p1 - deposit unit=10 amount=15",
            "EE-AI 120 p1 - deposit unit=10 amount=15",
            "EE-AI 60006 p1 next next.death unit=citizen id=10 x=1 y=1",
            "EE-AI 60008 p1 next next.death unit=citizen id=13 x=1 y=1",
            arrival(60009, 15),
        ]
        s = arrivals.measure(rows, 1, 60006)
        mixed = [row.replace("unit=citizen id=11", "unit=female_citizen id=11") for row in rows]
        self.assertEqual(s, arrivals.measure(mixed, 1, 60006))
        self.assertEqual((s["orders"], s["exposed_orders"], s["alternative"]), (2, 2, 1))
        self.assertEqual((s["arrivals"], s["exposed"], s["delivered"], s["median_first_ms"]), (4, 1, 1, 96))
        self.assertEqual((s["lost"], s["off_map"], s["lost_before_delivery"]), (3, 1, 1))
        self.assertEqual(s["exposed_lost_before_delivery"], 1)
        self.assertEqual((s["minute_observed"], s["minute_delivered"], s["minute_lost"]), (3, 1, 1))

    def test_malformed_receipts_and_sightings(self):
        for extra in ([center(2, 51, 1)], [receipt(2, 51)], [receipt(2, 51), center(3, 51, 1)],
                      [receipt(2, 51), center(2, 52, 1)], [arrival(2, 10)]):
            with self.assertRaises(ValueError):
                arrivals.measure([arrival(1, 10), *extra], 1, 100)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            arrivals.measure([], 1, 100)

    def test_epoch_front_of_queue_is_not_new_hiring(self):
        lines = [arrival(1, 50), receipt(2, 70).replace("train", "cancel"),
                 receipt(2, 70).replace("train", "research").replace("1074", "3"), receipt(2, 70)]
        data = arrivals.measure(lines, 1, 10)
        self.assertEqual((data["orders"], data["restored"]), (0, 1))
        with self.assertRaises(ValueError):
            arrivals.measure(lines[:-1] + [receipt(2, 71)], 1, 10)
        with self.assertRaises(ValueError):
            arrivals.measure(lines[:-1] + [receipt(2, 70).replace("n=1", "n=2")], 1, 10)

    def test_verified_watch_and_common_cutoff(self):
        with TemporaryDirectory() as root:
            watch, change, control = [Path(root) / name for name in ("watch", "change", "resume-10")]
            checkpoint = {"at_ms": 10}
            config = {"checkpoint": checkpoint, "candidate_seat": 1, "source": root}
            control.mkdir()
            (control / "verified.json").write_text(json.dumps(checkpoint))
            (control / "ticks").write_text("verified")
            watch.mkdir()
            (watch / "ticks").write_text("verified")

            def save(folder, first, end):
                folder.mkdir(exist_ok=True)
                (folder / "config.json").write_text(json.dumps(config))
                (folder / "positions.csv").write_text(
                    "seed,policy,first_sample_ms,last_sample_ms\n"
                    f"506,control,{first},{end}\n506,candidate,{first},{end}\n")
                (folder / "game.log").write_text(arrival(15, 5) + "\n" + arrival(90, 6))

            save(watch, 11, 100)
            save(change, 11, 80)
            self.assertEqual([r["arrivals"] for r in arrivals.rows(watch)], [2])
            self.assertEqual([(r["arrivals"], r["end_ms"]) for r in arrivals.rows(watch, change)],
                             [(1, 80), (1, 80)])
            self.assertEqual([r["policy"] for r in arrivals.rows(watch, change, label="exitpair")],
                             ["exitwatch", "exitpair"])
            with self.assertRaisesRegex(ValueError, "distinct"):
                list(arrivals.rows(watch, change, label="exitwatch"))
            save(change, 14, 80)
            with self.assertRaisesRegex(ValueError, "mismatched"):
                list(arrivals.rows(watch, change))
            config["candidate_seat"] = 2
            save(change, 11, 80)
            with self.assertRaisesRegex(ValueError, "mismatched"):
                list(arrivals.rows(watch, change))
            (watch / "ticks").write_text("drift")
            with self.assertRaisesRegex(ValueError, "changed the game"):
                list(arrivals.rows(watch))


if __name__ == "__main__":
    unittest.main()
