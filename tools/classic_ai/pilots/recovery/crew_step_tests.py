from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crew_step


def event(ms, text, seat=1):
    return f"EE-AI {ms} p{seat} next {text} | f=500"


def first_move(ids=(4, 7), mode="step"):
    digest = crew_step.cover.retreat_audit.fingerprint(ids)
    crew = ",".join(map(str, ids))
    return [
        event(1000, f"next.cmd move n=2 a=10 b=15 ids={digest} first={ids[0]} result=ok"),
        event(1000, f"next.print classic_lua cutters.pull at=11,16 to=10,15 mode={mode}"
                    f" n=2 ids={crew} foes=9 nearby=6"),
    ]


class CrewStep(unittest.TestCase):
    def test_requires_the_accepted_sidestep_with_the_same_workers(self):
        self.assertEqual(crew_step.first_step(first_move(), 1, 1100), (1000, (4, 7), "11,16", "10,15"))
        with self.assertRaises(ValueError):
            crew_step.first_step(first_move()[:1] + first_move((4, 8))[1:], 1, 1100)
        with self.assertRaises(ValueError):
            crew_step.first_step(first_move(mode="home"), 1, 1100)
        with self.assertRaises(ValueError):
            crew_step.first_step(first_move(), 1, 999)

    def test_only_solo_jobs_and_real_credits_in_the_interval(self):
        lines = [
            event(999, "deposit unit=7 amount=10 res=3"),
            event(1000, "deposit unit=4 amount=15 res=3"),
            event(1001, "deposit unit=4 amount=15 res=6"),
            event(1002, "deposit unit=7 amount=0 res=3"),
            event(1003, "deposit unit=7 amount=12 res=3", 2),
            event(1004, "next.cmd repair n=1 first=7 result=ok"),
            event(1005, "next.cmd repair n=1 first=7 result=ok"),
            event(1006, "next.cmd build n=1 first=4 result=failed"),
            event(1007, "next.cmd build n=2 first=4 result=ok"),
            event(1008, "next.cmd gather n=1 first=9 result=ok"),
            event(1010, "deposit unit=7 amount=15 res=3"),
        ]
        self.assertEqual(crew_step.work(lines, 1, 1000, 1010, (4, 7)),
                         dict(credited=1, solo_jobs=1, repairs=1, builds=0))


    def test_wider_trial_steps_leave_the_original_audit_strict(self):
        move = [line.replace("at=11,16", "at=14,21") for line in first_move()]
        with self.assertRaises(ValueError):
            crew_step.first_step(move, 1, 1100)
        self.assertEqual(crew_step.move_description(move, 1, 1100, True),
                         dict(call_ms=1000, sent="4,7", target="10,15"))
        self.assertEqual(crew_step.move_description(move, 2, 1100, True),
                         dict(call_ms=None, sent="", target=""))
        with self.assertRaises(ValueError):
            crew_step.move_description([line.replace("14,21", "15,21") for line in move], 1, 1100, True)

    def test_substituting_one_member_is_not_the_same_crew(self):
        self.assertEqual(crew_step.additions((10, 11), "11,12"), (12,))
        self.assertEqual(crew_step.additions((10, 11), "11,10"), ())
        self.assertEqual(crew_step.additions((10, 11), ""), ())