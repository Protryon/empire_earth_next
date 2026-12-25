"""Validate the work-site fight, pull, order receipt and loss records."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pursuit as p


def trial():
    c = p.Chase(1843, 1, 1, 1, 4, 32, 0, "normal")
    lines = [f"EE-AI {t} p0 sim hash units=2/a rng=b inputs=0 ai=c" for t in range(100, 60000, 10000)]
    for seat in (1, 2):
        lines += [f"EE-AI 100 p{seat} next next.script name=arena",
                  f"EE-AI 100 p{seat} cp start cheats=none cheating=0 difficulty=1 personality=balanced "
                  f"cost100=100 engine=arena",
                  f"EE-AI 100 p{seat} next next.print chase.case token={c.settings()['token']} policy=mode0"]
    for i in range(24):
        lines.append(f"EE-AI 1100 p1 next next.print chase.worker id={i+1} site={30+i//6} "
                     f"x={57+i%3} y={51+(i//3)*2}")
    for i in range(4):
        lines.append(f"EE-AI 19000 p2 next next.print chase.raider id={40+i} type=inf02_spearman x=54 y={56+i}")
    lines += ["EE-AI 24000 p2 combat hit source=40 victim=2 hp=10",
              "EE-AI 24100 p1 next next.print classic_lua militia fight citizens=16 soldiers=0 raiders=4",
              "EE-AI 27500 p2 next next.cmd move n=4 a=26 b=58 result=ok",
              "EE-AI 27500 p2 next next.print chase.pull x=26 y=58 n=4",
              "EE-AI 30500 p1 combat hit source=2 victim=40 hp=5",
              "EE-AI 30500 p2 cp unit.death unit=inf02_spearman x=43 y=58 killer=1:citizen:c id=40",
              "EE-AI 41000 p1 next next.cmd stop n=2 result=ok",
              "EE-AI 41000 p1 next next.print classic_lua militia.pursuit first=2 target=41 stopped=2 selected=2 code=ok",
              "EE-AI 44500 p1 next next.death unit=citizen x=42 y=58 id=1 killer=2:b_guard_tower_paleo:t"]
    for t in range(1100, 60000, 1000):
        n = 24-int(t > 44500)
        lines.append(f"EE-AI {t} p1 next next.print chase.sample alive={n} working={n} fighting=0 "
                     f"far=0 amount={30000-t//10} | g={(t-1100)//1000}")
    return c, sorted(lines, key=lambda s: int(s.split()[1]))


def stats(a="", b=""):
    case, lines = trial()
    return p.read((s.replace(a, b) for s in lines), case, "arena", 60000)


class Pursuit(unittest.TestCase):
    def test_schedule(self):
        labels = ["normal", "early"]
        cases = list(p.cases([1951], labels))
        self.assertEqual(len(cases), 96)
        self.assertEqual(len({c.encounter() for c in cases}), 48)
        self.assertEqual(len(list(p.cases([1951], labels, quick=True))), 16)
        for seeds, names in (([1, 1], labels), ([1], ["foo", "foo"]), ([1], ["ok", "../bad"])):
            with self.assertRaises(ValueError):
                list(p.cases(seeds, names))

    def test_workers_and_raiders_are_distinct(self):
        row = stats()
        self.assertEqual((row["first_crew"], row["stopped"], row["stop_ms"]), (16, 2, 41000))
        self.assertEqual((row["attackers_lost"], row["distant_attackers_lost"], row["worker_damage"]), (1, 0, 5))
        self.assertEqual((row["workers_lost"], row["distant_losses"], row["tower_kills"]), (1, 1, 1))
        self.assertEqual((row["final_jobs"], row["delivered"], row["extracted"]), (23, 58, 5800))

    def test_matched_contact(self):
        original = stats()
        self.assertNotEqual(stats("hp=10", "hp=9")["opening"], original["opening"])
        later = stats("hp=5", "hp=3")
        self.assertEqual(original["opening"], later["opening"])
        self.assertNotEqual(original["replay"], later["replay"])

    def test_bad_arms_or_incomplete_traces(self):
        for a, b in (("cheating=0", "cheating=1"), ("x=26", "x=27"), ("policy=mode0", "policy=mode2"),
                     ("unit=citizen", "unit=inf02_spearman"), ("next.death", "missing"),
                     ("stop n=2", "stop n=1"), ("x=54", "x=48"), ("site=30", "site=31"),
                     ("next.cmd move", "next.cmd attack"), ("59100 p1 next next.print", "59100 p1 cp missing"),
                     ("result=ok", "result=refused")):
            with self.subTest(field=a), self.assertRaises(ValueError):
                stats(a, b)


if __name__ == "__main__":
    unittest.main()
