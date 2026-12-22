import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_care


def trace(ms, line):
    return f"EE-AI {ms} p1 next next.print classic_lua clinic.{line}"


def move(ms=100, unit=45):
    return f"EE-AI {ms} p1 next next.cmd move n=1 a=10 b=9 first={unit} result=ok"


def visit(ms=100):
    return trace(ms, "visit id=45 cls=spear site=75 x=10 y=9 hp=24 max=80 d=36")


class GuardCareTests(unittest.TestCase):
    def test_actual_visits_stop_at_the_paired_cutoff(self):
        with tempfile.TemporaryDirectory() as d:
            old, new = Path(d) / "old.log", Path(d) / "new.log"
            old.write_text("")
            new.write_text("\n".join([move(), visit(), move(200), visit(200)]) + "\n")
            case = dict(seed="682", seat="1", last_sample_ms="199")
            pair = [(dict(case, policy="control"), old), (dict(case, policy="homecare"), new)]
            before, after = guard_care.games([pair])
            self.assertEqual(before["visits"], 0)
            self.assertEqual((after["visits"], after["pending"], after["restarted"]), (1, 1, 0))
            self.assertEqual(after["end_ms"], 199)

    def test_fixed_time_after_return(self):
        logs = [move(), visit(), trace(35100, "end id=45 why=well near=1 ms=35000 hp=74 gain=50"),
                trace(60100, "sample id=45 sec=60 elapsed=60000 hp=80 max=80 cls=spear d=2 doing=idle"),
                trace(120100, "sample id=45 sec=120 elapsed=120000 hp=0 max=0 cls=- d=-1 doing=-")]
        rows = guard_care.observe(logs, 1, 120100, True)
        self.assertEqual((rows["visits"], rows["well"], rows["live_gain"]), (1, 1, 50))
        self.assertEqual((rows["hp60"], rows["hp120"]), ("80", "0"))
        self.assertIsNone(guard_care.observe(logs, 1, 120099, True)["hp120"])

    def test_neutral_and_restarted_visit(self):
        rows = guard_care.observe([visit(), visit(6000)], 1, 8000, False)
        self.assertEqual((rows["visits"], rows["patients"], rows["restarted"], rows["pending"]), (2, 1, 1, 1))
        self.assertEqual(guard_care.observe([visit()], 2, 8000, True)["visits"], 0)

    def test_unmatched_records(self):
        cases = [[visit()], [move(99), visit()], [move(unit=7), visit()],
                 [move(), visit(), trace(450, "end id=45 why=well near=1 ms=350 hp=70 gain=45")],
                 [move(), visit(), trace(30100, "sample id=44 sec=30 elapsed=30000")],
                 [move(), visit(), trace(30100, "sample id=45 sec=60 elapsed=30000")]]
        for events in cases:
            with self.subTest(events=events), self.assertRaises(ValueError):
                guard_care.observe(events, 1, 90000, True)


if __name__ == "__main__":
    unittest.main()
