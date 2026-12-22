import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import redirected_crews as moves
import retreat_audit


class Redirects(unittest.TestCase):
    def setUp(self):
        self.ids = [7, 4, 13, 9, 6]
        digest = retreat_audit.fingerprint(self.ids)
        prefix = "EE-AI 20 p1 next "
        self.log = [
            prefix + "next.print classic_lua militia.away n=5 from=22,7 to=10,11",
            prefix + "next.print classic_lua militia run citizens=5 soldiers=1 raiders=6",
            prefix + f"next.members move ids={digest} units=7,4",
            prefix + f"next.members move ids={digest} units=13,9,6",
            prefix + f"next.cmd move n=5 a=10 b=11 ids={digest} first=7 result=ok",
        ]

    def test_only_redirects_in_scope(self):
        away = self.log[0]
        records = [away.replace("n=5", f"n={n}") for n in (4, 5, 19, 20)]
        records.extend([away.replace("p1", "p2"), away.replace("20 ", "30 ")])
        self.assertEqual([d["n"] for _, d in moves.redirects(records, 1, 20)], ["5", "19"])
        with self.assertRaisesRegex(ValueError, "unchanged"):
            list(moves.redirects([away.replace("10,11", "22,7")], 1, 20))

    def test_exact_group_and_goal(self):
        self.assertEqual(moves.roster(self.log, 1, 20, 5, "10,11"), self.ids)
        with self.assertRaisesRegex(ValueError, "destination"):
            moves.roster(self.log, 1, 20, 5, "22,7")
        for before, after in (("soldiers=1", "soldiers=2"), ("raiders=6", "raiders=5"),
                              ("13,9,6", "9,13,6"), ("ok", "failed"), ("next.cmd move", "next.cmd attack")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                moves.roster([s.replace(before, after) for s in self.log], 1, 20, 5, "10,11")

    def test_single_worker_fleeing_with_defenders(self):
        digest = retreat_audit.fingerprint([7])
        prefix = "EE-AI 20 p1 next "
        records = [prefix + "next.print classic_lua militia run citizens=1 soldiers=4 raiders=3",
                   prefix + f"next.cmd move n=1 a=10 b=11 ids={digest} first=7 result=ok"]
        self.assertEqual(moves.roster(records, 1, 20, 1, "10,11", outnumbered=False), [7])
        with self.assertRaisesRegex(ValueError, "wrong withdrawal"):
            moves.roster(records, 1, 20, 1, "10,11")
        for old, new in (("first=7", "first=1"), ("ok", "failed"), ("n=1", "n=2")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                moves.roster([s.replace(old, new) for s in records], 1, 20, 1, "10,11", outnumbered=False)

    def test_count_people_and_deliveries_through_cutoff(self):
        events = ["EE-AI 20 p1 - deposit unit=4 amount=15",
                  "EE-AI 21 p1 - deposit unit=4 amount=15",
                  "EE-AI 21 p1 - deposit unit=4 amount=19",
                  "EE-AI 21 p2 - deposit unit=7 amount=17",
                  "EE-AI 21 p1 - deposit unit=7 amount=0",
                  "EE-AI 22 p1 - deposit unit=8 amount=17",
                  "EE-AI 60020 p1 next next.death unit=citizen id=9",
                  "EE-AI 60021 p1 next next.death unit=citizen id=4",
                  "EE-AI 300021 p1 next next.death unit=citizen id=13"]
        result = moves.follow(events, 1, 20, 300020, self.ids)
        self.assertEqual(result, dict(first_minute_lost=1, group_lost=2, group_paid=1, group_deposit=34))
        self.assertIsNone(moves.follow(events, 1, 20, 60019, self.ids)["first_minute_lost"])
        with self.assertRaisesRegex(ValueError, "after death"):
            moves.follow(events + ["EE-AI 300022 p1 - deposit unit=13 amount=15"], 1, 20, 300022, self.ids)


if __name__ == "__main__":
    unittest.main()
