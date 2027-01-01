from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import woodline_alerts as audit


def wave(ms, ids=(1, 2, 3, 4), result="ok", seat=1):
    prefix = f"EE-AI {ms} p{seat} next next."
    move = (f"cmd move n={len(ids)} a=12 b=18 ids={audit.cover.retreat_audit.fingerprint(ids)} "
            f"first={ids[0]} result={result}")
    note = (f"print classic_lua cutters.pull at=18,25 home=12,18 n={len(ids)} "
            f"ids={','.join(map(str, ids))} foes=6 nearby=9")
    return [prefix + s + " | f=5" for s in (move, note)]


class WoodlineAlerts(unittest.TestCase):
    def test_extended_crew_needs_a_full_home_receipt(self):
        ids = tuple(range(1, 13))
        move, note = wave(7, ids)
        home = note.replace("home=", "mode=home to=").replace("nearby=9", "nearby=12")
        self.assertEqual(list(audit.recalls([move, home], 1, 7)), [(7, ids)])
        big, extra = wave(7, ids + (13,))
        extra = extra.replace("home=", "mode=home to=").replace("nearby=9", "nearby=13")
        step = home.replace("mode=home", "mode=step").replace("18,25", "14,18")
        run = home.replace("mode=home", "mode=run").replace("18,25", "16,18")
        for pair in ([big, extra], [move, step], [move, run], [move, home.replace("nearby=12", "nearby=11")],
                     [move.replace("n=12", "n=11"), home], [move, home.replace(",12 ", ",13 ")]):
            with self.assertRaises(ValueError):
                list(audit.recalls(pair, 1, 7))

    def test_measure_people_and_rolling_minute(self):
        lines = (wave(1, seat=2) + wave(20000) + wave(24000, (5, 6)) +
                 wave(74000, (7, 8)) + wave(80000) + wave(160000))
        events = list(audit.recalls(lines, 1, 90000))
        self.assertEqual(audit.burden(events), dict(alarms=4, calls=12, people=8, max_calls=2, peak_minute=8))
        self.assertEqual(audit.burden([])["peak_minute"], 0)

    def test_check_the_step_against_both_endpoints(self):
        move, note = wave(1)
        step = note.replace("at=18,25 home=", "mode=step at=14,18 to=")
        self.assertEqual(len(list(audit.recalls([move, step], 1, 1))), 1)
        for bad in (step.replace("14,18", "15,18"), step.replace("step", "other"),
                    step.replace("to=12,18", "to=13,18")):
            with self.assertRaises(ValueError):
                list(audit.recalls([move, bad], 1, 1))

    def test_runs_are_logged_separately_and_match_an_exit(self):
        move, note = wave(1)
        for x, y in ((18, 22), (18, 18), (16, 20), (12, 14)):
            run = note.replace("at=18,25 home=", f"mode=run at={x},{y} to=")
            self.assertEqual(len(list(audit.recalls([move, run], 1, 1))), 1)
        for x, y in ((12, 18), (14, 18), (15, 18), (16, 22), (18, 19), (18, 24), (20, 18)):
            bad = note.replace("at=18,25 home=", f"mode=run at={x},{y} to=")
            with self.assertRaises(ValueError):
                list(audit.recalls([move, bad], 1, 1))

    def test_require_the_actual_order(self):
        move, note = wave(5)
        for lines in ([note], wave(5, result="failed"), [move.replace("b=18", "b=19"), note],
                      [move, note.replace("1,2,3,4", "1,2,4,3")], [move, wave(6)[1]],
                      [move, move.replace("move ", "gather "), note]):
            with self.assertRaises(ValueError):
                list(audit.recalls(lines, 1, 99999))

    def test_count_each_eligible_person_once(self):
        for lines in (wave(7, (1, 1)), wave(7, tuple(range(1, 8))), wave(1) + wave(4000, (5,)),
                      wave(2) + wave(60001, (3,))):
            with self.assertRaises(ValueError):
                list(audit.recalls(lines, 1, 99999))


if __name__ == "__main__":
    unittest.main()
