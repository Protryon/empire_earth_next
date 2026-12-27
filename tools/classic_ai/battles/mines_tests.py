"""Check distraction credit, deployment and move receipts without launching the simulator."""
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mines as m


def example():
    case = m.Case(1843, 1, 1, 1, m.spec.SWORD, 3000, 1, 0, "trial")
    rows = [f"EE-AI {t} p0 sim hash units=2/a" for t in range(100, 90000, 10000)]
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
    for t in range(19000, 90000, 500):
        rows.append(f"EE-AI {t} p2 next next.print mine.focus targets=20:{10 if t < 31500 else 11}")
    for t in range(1000, 90000, 1000):
        rows.append(f"EE-AI {t} p1 next next.print mine.sample alive={6-int(t>31250)} hp=500 jobs=5 "
                    f"amount={500-t//1000} far=2 near={int(t>=27000)} guards={int(t>=22000)} pit=11,12,13,14,15")
    return case, sorted(rows, key=lambda row: int(row.split()[1]))


def check(case, rows):
    return m.read_trace(rows, case, "match0", 90000)


class Mines(unittest.TestCase):
    def test_reinforce_both_seats_with_and_without_attack_groups(self):
        panel = list(m.waves([217, 218], ["home", "rally"]))
        self.assertEqual(len(panel), 192)
        self.assertEqual({(x.seat, x.facing) for x in panel}, {(1, 1), (2, -1)})
        self.assertEqual(len({x.encounter() for x in panel}), 96)
        for a, b in zip(panel[::2], panel[1::2]):
            self.assertEqual(a.encounter(), b.encounter())
            self.assertEqual(a, m.Case(**a.record()))
            self.assertIn(a.settings()["initial"], (1, 3))
            self.assertIn(a.settings()["formations"], (0, 1))
            m.run.literal(a.settings()["formations"])
        old = example()[0]
        self.assertNotIn("initial", old.record())
        self.assertNotIn("formations", old.record())
        for invalid in (dict(initial=True), dict(initial=4), dict(delay=7000), dict(tower=0),
                        dict(count=10), dict(help=1), dict(formations=1), dict(approach=-1)):
            with self.assertRaises(ValueError):
                replace(panel[0], **invalid)

    def test_distinguish_the_first_guard_from_reinforcements(self):
        old, log = example()
        case = replace(old, count=20, initial=1, delay=12000, help=12, tower=7, tower_y=5)
        lines = ["EE-AI 1000 p1 next next.print mine.tower id=17 x=65 y=63 range=500 attack=75",
                 "EE-AI 25000 p1 - next.print classic_lua militia.assemble first=16 n=1 raiders=18 tower=17",
                 "EE-AI 33000 p1 next next.cmd attack n=2 a=20 first=40 result=ok",
                 "EE-AI 33000 p1 - next.print classic_lua militia.screen sent=2 at=58,58 raiders=18",
                 "EE-AI 33500 p1 combat hit source=40 victim=20 owner=2 hp=55"]
        for row in log:
            row = row.replace(old.settings()["token"], case.settings()["token"])
            if "mine.soldier id=16 " in row:
                row = row.replace("22000", "19000")
            if "mine.focus " in row:
                row += "".join(f",{i}:0" for i in range(21, 40))
            lines.append(row)
        for i in range(1, 20):
            lines.append(f"EE-AI 18900 p2 next next.print mine.soldier id={20+i} type={case.raider} "
                         f"x={53-i//5} y={56+i%5} hp=200")
        for i in range(11):
            lines.append(f"EE-AI 31000 p1 next next.print mine.soldier id={40+i} type={m.spec.PIKE} "
                         f"x={69+i//5} y={56+i%5} hp=150")
        lines.sort(key=lambda line: int(line.split()[1]))
        data, _ = check(case, lines)
        self.assertEqual((data["first_damage"], data["relief_damage"], data["guard_damage"]), (80, 55, 135))
        self.assertEqual((data["initial_left"], data["miners_at_relief"]), (1, 6))
        self.assertEqual((data["screens"], data["assemblies"]), (1, 1))
        self.assertEqual(data["military_exchange"], 0)
        loss = [*lines, f"EE-AI 89900 p1 next next.death unit={m.spec.PIKE} id=40"]
        self.assertEqual(check(case, loss)[0]["military_exchange"], -m.spec.prices()[m.spec.PIKE])
        moved = [row.replace("x=65 y=58 hp=150", "x=64 y=58 hp=150") for row in lines]
        self.assertNotEqual(data["opening"], check(case, moved)[0]["opening"])
        for a, b in (("33500 p1 combat", "28500 p1 combat"), ("guard=16", "guard=40"),
                     ("first=16 n=1", "first=40 n=1"), ("31000 p1 next next.print mine.soldier id=41",
                                                        "21000 p1 next next.print mine.soldier id=41"),
                     ("first=16 n=1", "first=16 n=2"), ("a=20 first=40", "a=10 first=40"),
                     ("a=20 first=40", "a=20 first=10"), ("tower=17", "tower=79"), ("sent=2 at=", "sent=3 at=")):
            with self.assertRaises(ValueError, msg=a):
                check(case, [line.replace(a, b) for line in lines])

    def test_tower_before_enemy_roll_call_and_receipt(self):
        case, rows = example()
        front = replace(case, tower=-3, tower_y=0)
        rows = [r.replace(case.settings()["token"], front.settings()["token"])
                .replace("guard=16", "guard=17 cover=tower") for r in rows]
        rows += ["EE-AI 1000 p1 next next.print mine.tower id=17 x=55 y=58 range=500 attack=75",
                 "EE-AI 18500 p1 combat hit source=17 victim=20 owner=2 hp=75",
                 "EE-AI 29000 p1 combat hit source=17 victim=20 owner=2 hp=45",
                 "EE-AI 25500 p2 combat hit source=20 victim=17 owner=1 hp=20"]
        rows.sort(key=lambda row: int(row.split()[1]))
        row, _ = check(front, rows)
        self.assertEqual((row["tower_steps"], row["tower_before"], row["tower_damage_30s"],
                          row["tower_damage"], row["tower_received"], row["store_damage"]),
                         (1, 75, 45, 120, 20, 0))
        self.assertEqual((row["crew_gold"], row["crew_work_ms"], row["crew_focus_ms"]), (60, 300000, 58750))
        self.assertEqual((row["crew_damage"], row["crew_lost"], row["crew_alive_ms"]), (150, 1, 313250))
        point = "EE-AI 62000 p1 cp unit.death unit=pathpoint id=29 x=55 y=58"
        lost = "EE-AI 62000 p1 cp building.lost unit=b_guard_tower_bronze id=17 x=55 y=58"
        final, _ = check(front, rows+[point, lost])
        self.assertEqual(final["tower_lost"], 1)
        for extra in ([point], [point, point, lost], [point.replace("x=55", "x=59"), lost],
                      [point.replace("id=29", "id=17"), lost]):
            with self.assertRaises(ValueError):
                check(front, rows+extra)
        for old, new in (("cover=tower", ""), ("18500", "17500"), ("18500 p1", "18500 p2"),
                         ("x=55", "x=56"), ("victim=17", "victim=36"), ("guard=17", "guard=16"),
                         ("source=17", "source=77")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                check(front, [r.replace(old, new) for r in rows])

    def test_interception_has_no_invented_worker_clock(self):
        case = replace(example()[0], tower=-3, tower_y=0, help=0, delay=0)
        miners = set(range(10, 16))
        samples = [m.Sample(t, 6, 660, 6, amount, 2, 0, 0, frozenset(miners))
                   for t, amount in ((1000, 500), (79000, 441))]
        focus = [(19000, {20: 10}), (79000, {})]

        def score(impacts, deaths):
            return m.measure(case, samples, focus, miners, {20}, set(), impacts, deaths, [], 0, [],
                             500, 80000, tower=17)

        hits = [(20000, 17, 20, 75)]
        row, attackers = score(hits, {20: 20000})
        self.assertEqual((attackers, row["first_ms"], row["focus_ms"], row["tower_damage_30s"]),
                         ([], None, None, None))
        self.assertEqual((row["crew_focus_ms"], row["crew_lost"], row["killed"]), (1000, 0, 1))
        self.assertEqual((row["alive"], row["extracted"], row["raiders_left"]), (6, 59, 0))
        with self.assertRaises(ValueError):
            score([], {20: 20000})
        with self.assertRaises(ValueError):
            score(hits, {})

    def test_tower_deployments(self):
        for variant, total in (("towers", 96), ("placement", 224), ("sides", 448), ("mass", 288)):
            games = list(m.cases([1981], ["a", "b"], **{variant: True}))
            self.assertEqual(len({c.encounter() for c in games}), total)
            self.assertEqual(len(games), total*2)
            for case in games:
                self.assertEqual(case, m.Case(**case.record()))
        for bad in (dict(tower=True), dict(tower_y=5), dict(tower=-3, tower_y=1),
                    dict(tower=3, tower_y=True), dict(approach=1), dict(approach=2)):
            with self.assertRaises(ValueError):
                replace(example()[0], **bad)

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
