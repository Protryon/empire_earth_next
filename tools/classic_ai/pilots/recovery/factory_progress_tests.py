from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import factory_progress as study


def note(t, body):
    return f"EE-AI {t} p2 next next.print classic_lua {body} | w=0"


def order(t, body, status="ok"):
    return f"EE-AI {t} p2 next next.cmd {body} result={status} | w=0"


def opened():
    return [note(5, "build.queue b_siege_factory e=3"),
            note(6, "army.raid sent=19"), note(8, "army.raid sent=20"),
            order(10, "build a=63 b=29 n=1"), note(10, "build.start b_siege_factory")]


def run(events):
    return study.production(events + ["EE-GAME 40 p2 sample epoch=3"], 2, 40,
                            {"63": "b_siege_factory"}, {"4": "gun_siege04_catapult", "1": "ram"})


class FactoryProgressTests(unittest.TestCase):
    def test_receipts_from_the_first_producer_only(self):
        row = run([*opened(), note(11, "army.raid sent=25"), order(12, "build a=63 b=30 n=1"),
                   order(13, "train n=1 first=30 a=4 b=1"),
                   order(15, "train n=0 first=29 a=4 b=2", "refused"),
                   order(21, "train n=1 first=29 a=1 b=1"),
                   order(23, "train n=2 first=29 a=4 b=4")])
        self.assertEqual((row["factories"], row["first_factory"], row["wait_ms"]), (2, 29, 5))
        self.assertEqual((row["first_train_ms"], row["first_gun_ms"]), (21, 23))
        self.assertEqual((row["trained"], row["guns"]), (3, 2))
        self.assertEqual((row["raids_waiting"], row["large_waiting"]), (2, 1))

    def test_unfilled_queue_and_late_start(self):
        row = run([*opened()[:3], "EE-GAME 40 p2 sample epoch=3",
                   order(40, "build a=63 b=29 n=1"), note(40, "build.start b_siege_factory")])
        self.assertIsNone(row["wait_ms"])
        self.assertIsNone(row["first_gun_ms"])
        self.assertEqual((row["queue_ms"], row["raids_waiting"], row["trained"]), (5, 2, 0))
        self.assertEqual(run([note(8, "army.raid sent=40")])["raids_waiting"], 0)

    def test_reject_unmatched_starts_and_invalid_receipts(self):
        for events in (opened()[1:], opened()[:-1], opened()[:3] + opened()[4:],
                       opened() + [order(15, "train n=3 first=29 a=4 b=2")]):
            with self.assertRaises(ValueError):
                run(events)


if __name__ == "__main__":
    unittest.main()
