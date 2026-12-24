"""Check intact returns, changed IDs, censored waits and the separation of land tasks."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_reform as study


def note(t, body):
    return f"EE-AI {t} p2 next next.print classic_lua {body} | f=0"


BACK = note(240, "army.raid done ms=140 sent=16 back=16 why=fled task=retreat")
HOLD = note(242, "party.held at=240 size=16 group=6 id=33 class=bow till=60240")
MESSAGES = [note(120, "party.swap id=5 old=10 new=33"), BACK, HOLD,
            note(300, "army.task id=6 mission=2 territory at=10,22 units=5 navy"),
            note(400, "army.task id=6 mission=2 territory at=4,11 units=6"),
            note(500, "army.task id=7 mission=1 location at=2,5 units=20")]
ROSTER = {100: list(map(str, range(1, 17))), 60_240: ["8", "10", "33"]}
RAIDS = [dict(at_ms=100, duration_ms=140, back=16, group="5"),
         dict(at_ms=60_240, duration_ms=130, back=3, group="7", members=3, hits=4)]


def follow(messages=MESSAGES, end=72_000):
    parties = [p for p in RAIDS if p["at_ms"] <= end]
    return list(study.follow(ROSTER, parties, end, *study.receipts(messages, 2, 100, end)))


class Reform(unittest.TestCase):
    def test_exact_limit_and_active_roster(self):
        row, = follow()
        self.assertEqual((row["repeat"], row["same_id"], row["again_60"], row["next_hits"]), (2, 1, 1, 4))
        self.assertEqual((row["group_task_ms"], row["group_units"]), (400, 6))

    def test_short_and_long_observations(self):
        row, = follow(end=60_239)
        self.assertIsNone(row["next_ms"])
        self.assertIsNone(row["again_60"])
        row, = study.follow(ROSTER, RAIDS[:1], 60_240, *study.receipts([BACK], 2, 0, 1000))
        self.assertEqual(row["again_60"], 0)
        self.assertIsNone(row["again_120"])
        self.assertIsNone(row["held_ms"])

    def test_reject_invalid_reservations(self):
        for bad in ([HOLD], [BACK, HOLD], [BACK, HOLD, HOLD], [BACK, HOLD.replace("60240", "70240")],
                    [BACK.replace("back=16", "back=15"), HOLD], [BACK.replace("task=retreat", "task=defend"), HOLD]):
            with self.assertRaises(ValueError):
                follow(bad)


if __name__ == "__main__":
    unittest.main()
