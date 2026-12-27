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

    def test_recall_matches_group_size_and_decision(self):
        risk = "dispatch.outmatched id=3 here=5,3 n=8 own=50 guard=55 foe=100"
        release = "dispatch.release id=3 task=attack why=home at=11,12 n=8"
        lines = [log(2, release), log(4, risk, seat=2), log(5, risk), log(5, release)]
        self.assertEqual(study.recall(lines, 1, 4), ({"outmatched": 0}, None))
        tally, first = study.recall(lines, 1, 5)
        self.assertEqual(tally["outmatched"], 1)
        self.assertEqual((first[0], first[1], first[2]["at"], first[2]["guard"]), (5, 3, "11,12", "55"))
        for bad in ([], [log(6, release)], [log(5, release.replace("n=8", "n=7"))],
                    [log(5, release.replace("id=3", "id=4"))], [log(5, release.replace("home", "stalled"))]):
            with self.assertRaises(ValueError):
                study.recall([log(5, risk)] + bad, 1, 7)

    def test_cover_keeps_the_original_deployment_and_actual_return_distinct(self):
        lines = [log(9, "army.returned id=4 n=7 home=1"),
                 log(10, "dispatch.cover id=4 here=6,8 n=8 ranged=5 to=1,3"),
                 log(10, "dispatch.release id=4 task=attack why=home at=11,12 n=8"),
                 log(11, "army.returned id=5 n=4 home=1"),
                 log(12, "army.returned id=4 n=6 home=0")]
        _, decision = study.recall(lines, 1, 50)
        self.assertEqual((decision[2]["to"], decision[2]["at"]), ("1,3", "11,12"))
        self.assertEqual(study.returned(lines, 1, 4, 10, 12), dict(return_ms=12, returned=6, arrived=0))
        self.assertIsNone(study.returned(lines, 1, 4, 10, 11)["returned"])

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
