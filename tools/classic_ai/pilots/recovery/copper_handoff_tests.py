"""Match exact army and raid roster IDs on the pivot after an escape."""
from pathlib import Path
import sys
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_handoff as study


def event(t, body):
    return f"EE-AI {t} p2 next next.print classic_lua {body} | f=108"


DATA = [
    event(100, "party.sent id=4 n=2 phase=2 members=20,21"),
    event(100, "army.raid sent=2 enemy=1"),
    event(130, "party.need id=5 slots=4 k=1 classes=rider,bow,rider"),
    event(130, "party.need id=5 slots=4 k=4 classes=ram"),
    event(170, "army.raid done ms=70 sent=2 back=2 why=fled task=retreat"),
    event(170, "party.filled id=5 mission=2 slots=2 n=2 k=1 ids=20,28"),
    event(185, "party.pool id=3 available=20 min=16 next=190 threat=0 push=0"),
    event(190, "party.pool id=3 available=20 min=16 next=190 threat=0 push=0"),
    event(190, "party.sent id=6 n=3 phase=2 members=21,30,31"),
    event(190, "army.raid sent=4 enemy=1"),
]


def replay(events=DATA):
    return study.follow(events, 2, 90, 500, 0)


class Handoff(unittest.TestCase):
    def test_membership(self):
        r = replay()
        self.assertEqual((r["at_ms"], r["return_ms"], r["transfer_ms"]), (100, 170, 170))
        self.assertEqual(r["classes"], "bow=1/ram=1/rider=2")
        self.assertEqual((r["ready_ms"], r["available"], r["delay_ms"]), (190, 20, 20))
        self.assertEqual((r["from_raid"], r["filled"], r["left"]), (1, 2, 2))
        self.assertEqual((r["next_units"], r["repeated"], r["also_transferred"]), (3, 1, 0))
        self.assertIsNone(replay(DATA[:-2])["next_ms"])

    def test_invalid_membership(self):
        for k, a, b in ((0, "20,21", "20,20"), (1, "sent=2", "sent=1"), (0, "n=2", "n=3"),
                        (3, "k=4", "k=5"), (4, "back=2", "back=1"),
                        (5, "ids=20,28", "ids=20,20"), (5, "ids=20,28", "ids=23,28"),
                        (5, "n=2", "n=3"), (7, "min=16", "min=20")):
            src = DATA.copy()
            src[k] = src[k].replace(a, b)
            with self.subTest(k=k), self.assertRaises(ValueError):
                replay(src)


if __name__ == "__main__":
    unittest.main()
