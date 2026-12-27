"""Check that only a rapid change of land objective counts as a turnback."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import turnbacks as study


def log(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} next next.print classic_lua {body} | f=0"


def task(ms, x, *, group=9, n=6):
    return log(ms, f"army.task id={group} mission=2 territory at={x},7 units={n}")


class TurnbackTests(unittest.TestCase):
    def test_milliseconds_groups_and_overlapping_triples(self):
        events = [task(0, 4), task(5, 2, group=8), task(580000, 16), task(600000, 4), task(610000, 16)]
        tally, first = study.changes(events, 1, 610000)
        self.assertEqual(tally, dict(territory=5, turns=2, continued=0))
        self.assertIsNone(first)
        self.assertEqual(study.changes(events, 2, 610000)[0]["turns"], 0)
        self.assertEqual(study.changes(events, 1, 599999)[0]["turns"], 0)
        for other in (task(579999, 16), task(580000, 15), task(580000, 16, n=5)):
            self.assertEqual(study.changes([events[0], other, events[3]], 1, 600000)[0]["turns"], 0)

    def test_interruption_and_confirmation(self):
        begin = [task(1, 4), task(2, 17)]
        for body in ("army.task id=9 mission=0 peace at=4,8 units=6", "dispatch.release id=9 why=home"):
            seq = begin + [log(3, body), task(4, 4)]
            self.assertEqual(study.changes(seq, 1, 5)[0]["turns"], 0)
        seq = begin + [log(3, "army.continue id=9 here=20,3 at=17,7 n=6"), task(4, 4)]
        tally, first = study.changes(seq, 1, 5)
        self.assertEqual((tally["turns"], tally["continued"], first[:2]), (1, 1, (3, 9)))

    def test_return_trip_cannot_count_as_progress(self):
        def point(ms, x):
            return f"EE-AI {ms} p1 next next.print group id=9 task=attack x={x} y=7 | f=0"
        seq = [point(4, 17), point(12, 21), log(14, "dispatch.release id=9 why=stalled"), point(17, 17)]
        out = study.progress(seq, 1, 9, 10, 20, dict(here="20,3", at="17,7"))
        self.assertEqual(out, dict(observations=1, distance=5, closest=4, release="stalled"))

    def test_same_id_needs_same_soldiers(self):
        def deployed(unit):
            return [log(1, f"army.march id=8 n=1 at=1 ids={unit}:inf04_phalanx"),
                    log(1, f"army.roster id=8 units={unit}")]
        self.assertEqual(study.party([deployed(4), deployed(4)], 1, 2, 8), (1, {"4": "inf04_phalanx"}))
        with self.assertRaises(ValueError):
            study.party([deployed(4), deployed(5)], 1, 2, 8)


if __name__ == "__main__":
    unittest.main()
