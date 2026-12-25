"""Check distraction credit, deployment and move receipts without launching the simulator."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mines as m


def example():
    case = m.Case(1843, 1, 1, 1, m.spec.SWORD, 3000, 1, 0, "trial")
    rows = [f"EE-AI {t} p0 sim hash units=2/a" for t in range(100, 60000, 10000)]
    for p in (1, 2):
        rows.extend([f"EE-AI 100 p{p} next next.script name=match0",
                     f"EE-AI 100 p{p} cp start engine=match0 cheats=none cheating=0 cost100=100 "
                     f"difficulty=1 personality=balanced",
                     f"EE-AI 100 p{p} next next.print mine.case token={case.settings()['token']} policy=mode0"])
    rows.append("EE-AI 1000 p1 next next.print mine.start mine=1 x=58 y=58 amount=500 store=2")
    for i in range(6):
        rows.append(f"EE-AI 1000 p1 next next.print mine.miner id={10+i} x={57+i%3} y={56+4*(i//3)} hp=100")
    rows.extend([f"EE-AI 19000 p2 next next.print mine.soldier id=20 type={case.raider} x=53 y=58 hp=200",
                 f"EE-AI 22000 p1 next next.print mine.soldier id=16 type={m.spec.PIKE} x=65 y=58 hp=150",
                 "EE-AI 24000 p2 combat hit source=20 victim=10 owner=1 hp=50",
                 "EE-AI 24000 p1 - next.print mine.hit worker=10 attacker=20",
                 "EE-AI 24000 p1 next next.cmd move n=1 a=59 b=57 first=10 result=ok",
                 "EE-AI 24000 p1 - next.print classic_lua militia.step worker=10 mine=1 site=58,58 "
                 "from=57,57 to=59,57 elapsed=0 guard=16",
                 "EE-AI 28000 p1 combat hit source=16 victim=20 owner=2 hp=80",
                 "EE-AI 31250 p2 combat hit source=20 victim=10 owner=1 hp=50",
                 "EE-AI 31250 p1 next next.death unit=citizen id=10",
                 "EE-AI 34000 p2 combat hit source=20 victim=11 owner=1 hp=50"])
    for t in range(19000, 60000, 500):
        rows.append(f"EE-AI {t} p2 next next.print mine.focus targets=20:{10 if t < 31500 else 11}")
    for t in range(1000, 60000, 1000):
        rows.append(f"EE-AI {t} p1 next next.print mine.sample alive={6-int(t>31250)} hp=500 jobs=5 "
                    f"amount={500-t//1000} far=2 near={int(t>=27000)} guards={int(t>=22000)} pit=11,12,13,14,15")
    return case, sorted(rows, key=lambda row: int(row.split()[1]))


def check(case, rows):
    return m.read_trace(rows, case, "match0", 60000)


class Mines(unittest.TestCase):
    def test_credit_a_fatal_distraction(self):
        row, (attacker,) = check(*example())
        self.assertEqual(row["first_dead"], 1)
        self.assertEqual(row["first_life_ms"], 7250)
        self.assertEqual(row["focus_ms"], 7250)
        self.assertEqual(attacker["focus_ms"], 7250)
        self.assertEqual(attacker["hits"], 2)
        self.assertEqual(attacker["next_miner_ms"], 10000)
        self.assertEqual(row["other_losses"], 0)
        self.assertEqual(row["other_damage"], 50)
        self.assertEqual(row["guard_near_ms"], 3000)
        self.assertEqual(row["guard_hit_ms"], 4000)
        self.assertEqual(row["other_work_before_help_ms"], 20000)
        self.assertEqual(row["other_work_ms"], 150000)
        self.assertEqual(row["gold_before_help"], 4)
        self.assertEqual(row["gold"], 30)
        self.assertEqual(row["alive"], 5)

    def test_a_switch_or_attacker_death_does_not_count_as_delay(self):
        pulses = [(t, {1: i}) for t, i in enumerate((10, 11, 0, 10, 10))]
        self.assertEqual(m.commitment(pulses, {}, 1, 10, 0, 4), 2)
        self.assertEqual(m.commitment(pulses, {1: 2}, 1, 10, 0, 4), 1)
        self.assertEqual(m.commitment(pulses, {10: 1}, 1, 10, 1, 4), 0)

    def test_reject_mismatched_worker_move_or_trace(self):
        case, rows = example()
        for before, after in (("worker=10 mine=1", "worker=11 mine=1"), ("mine=1 site", "mine=2 site"),
                              ("from=57,57", "from=55,57"), ("guard=16", "guard=19"),
                              ("result=ok", "result=bad"), ("a=59 b=57", "a=59 b=58"),
                              ("pit=11,12", "pit=11,11"), ("20:10", "20:10,20:10"),
                              ("policy=mode0", "policy=mode1")):
            with self.subTest(before=before), self.assertRaises(ValueError):
                check(case, [line.replace(before, after) for line in rows])
        for missing in (" 24500 ", " 50000 ", "next.death", "mine.hit", "sim hash", "mine.start"):
            with self.subTest(missing=missing), self.assertRaises(ValueError):
                check(case, [line for line in rows if missing not in line])
        with self.assertRaises(ValueError):
            check(replace(case, seed=100), rows)

    def test_no_help_is_a_control(self):
        case, rows = example()
        alone = replace(case, delay=0, help=0)
        filtered = [line.replace(case.settings()["token"], alone.settings()["token"])
                    .replace("near=1", "near=0").replace("guards=1", "guards=0")
                    for line in rows if not any(word in line for word in ("id=16", "source=16", "militia.step"))]
        row, _ = check(alone, filtered)
        self.assertIsNone(row["guard_hit_ms"])
        self.assertIsNone(row["guard_near_ms"])
        self.assertEqual(row["until_help_ms"], m.WINDOW)
        self.assertEqual(row["gold_before_help"], row["gold"])
        self.assertEqual(row["steps"], 0)

    def test_comparison_has_matching_cases_for_both_seats(self):
        sample = list(m.cases([1843], ["reference", "pilot"]))
        self.assertEqual(len(sample), 160)
        self.assertEqual(len({c.encounter() for c in sample}), 80)
        self.assertEqual({c.seat for c in sample}, {1, 2})
        for c, d in zip(sample[::2], sample[1::2]):
            self.assertEqual(c.encounter(), d.encounter())
            self.assertNotEqual(c.settings()["token"], d.settings()["token"])
        for strip in ([1843, 1843], [], [0], [True]):
            with self.assertRaises(ValueError):
                list(m.cases(strip, ["one", "two"]))
        for policies in (["one", "one"], ["one"], ["one", "../filename"]):
            with self.assertRaises(ValueError):
                list(m.cases([1843], policies))


if __name__ == "__main__":
    unittest.main()
