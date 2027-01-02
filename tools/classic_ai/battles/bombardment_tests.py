"""Real siege fixtures and the evidence needed to credit a covered shot."""
from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bombardment as b


class Bombardment(unittest.TestCase):
    def test_both_controllers_meet_identical_defenses(self):
        for panel, count in (("small", 16), ("waves", 48), ("repairs", 48), ("ages", 48), ("crossed", 48),
                             ("repair-lines", 72), ("repair-reverse", 72)):
            cases = list(b.schedule(panel))
            self.assertEqual(len(cases), 2*count)
            self.assertEqual(len({battle.encounter() for battle in cases}), len(cases))
            for ref, trial in zip(cases[::2], cases[1::2], strict=True):
                self.assertEqual(replace(ref, order="pilot"), trial)
                self.assertEqual(ref.order, "classic")
                self.assertEqual(ref.response, "hunt")
                self.assertEqual(list(ref.deployment()), list(trial.deployment()))
                self.assertEqual(b.s.Battle.read(ref.record()), ref)
                self.assertEqual(b.s.Battle.read(trial.record()), trial)
                self.assertEqual(ref.defense.count(b.s.BARRACKS), 1)
                self.assertIn(sum(k in b.s.TOWERS for k in ref.defense), (2, 3))
                self.assertEqual(ref.arrivals[0], 0)
                self.assertEqual(ref.arrivals.count(0), 1 + ref.defense.count("citizen"))

    def test_workers_have_an_idle_control_and_no_hidden_reinforcements(self):
        cases = list(b.repairs())
        for idle, fixing in zip(cases[::2], cases[1::2], strict=True):
            self.assertEqual(replace(idle, repair=True, label="repair"), fixing)
            self.assertEqual(list(idle.deployment()), list(fixing.deployment()))
            self.assertNotIn("repair", idle.record())
            self.assertNotIn("repair", idle.settings())
            self.assertEqual(fixing.settings()["repair"], 1)
            crew = [t for _, u, _, _, t in fixing.deployment() if u == "citizen"]
            self.assertIn(crew, [[0], [0, 0, 0]])
        with self.assertRaises(ValueError):
            replace(next(b.waves()), repair=True)
        with self.assertRaises(ValueError):
            replace(cases[0], repair=1)
        with self.assertRaises(ValueError):
            replace(cases[0], arrivals=(0, 7) + cases[0].arrivals[2:])
        with self.assertRaises(ValueError):
            replace(cases[0], attack=("citizen",))

    def test_same_formation_after_reversing_the_attacker(self):
        for a, b2 in zip(b.repair_lines(1), b.repair_lines(2), strict=True):
            self.assertEqual(replace(a, seat=2), b2)
            self.assertTrue(a.repair)
            self.assertEqual(len([t for t in a.attack if t not in b.s.GUNS]), 30)
            self.assertEqual(a.arrivals.count(39), {1982: 6, 1991: 12}[a.seed])

    def test_actual_german_repair_profiles_are_checked_exactly(self):
        for formation in b.repair_lines(1):
            hp, reported, attack = {3: (130, 129, 8), 5: (174, 174, 10), 8: (220, 219, 12)}[formation.epoch]
            worker = dict(hp=hp, max=reported, attack=attack)
            self.assertEqual(b.score.crew_start(formation, 2, worker), hp)
            for key in worker:
                with self.assertRaisesRegex(ValueError, "unexpected siege repair crew"):
                    b.score.crew_start(formation, 2, {**worker, key: worker[key]+1})
            if hp != reported:
                with self.assertRaisesRegex(ValueError, "unexpected starting health"):
                    b.score.crew_start(replace(formation, seat=2), 1, worker)

    def test_crossing_the_factor_of_escort_size(self):
        combos = Counter()
        for panel in ("ages", "crossed"):
            for army in list(b.schedule(panel))[::2]:
                guns = sum(k in b.s.GUNS for k in army.attack)
                troops = army.attack[guns:]
                combos[army.start_epoch, guns, army.label, len(troops), army.facing] += 1
                # Industrial has the same Grenadiers under both labels.
                types = 2 if army.label == "mixed" and army.start_epoch < 8 else 1
                self.assertEqual(len(set(troops)), types)
                self.assertEqual(Counter(army.arrivals), {0: 1, 29: 8, 51: 8, 73: 8})
        self.assertEqual(combos, {(age, guns, label, size, facing): 1 for age in range(3, 9)
                                  for guns in (2, 4) for label in ("mixed", "line")
                                  for size in (20, 32) for facing in (1, -1)})

    def test_repeated_grenadier_fights_get_one_vote(self):
        panels = [(name, [dict(panel=name, index=i, label=case.label, lost=0)
                          for i, case in enumerate(b.schedule(name))])
                  for name in ("waves", "ages", "crossed")]
        self.assertEqual(len(list(b.unique(panels))), 2 * (48 + 88))
        panels[-1][1][-1]["lost"] = 2
        with self.assertRaisesRegex(ValueError, "different observations"):
            list(b.unique(panels))

    def test_cover_follows_a_volley_at_the_same_tower(self):
        mark = "debugstring EE-AI 63 p1 next next.print classic_lua "
        shot = mark + "fort.volley group=3 target=7 type=b_guard_tower_middle"
        order = "attack n=1 a=7 first=11 result=ok"
        cmd = "EE-AI 67 p1 next next.cmd " + order + " | w=100"
        cover = mark + "fort.cover group=3 gun=11 tower=7 hp=650 guard=6"
        self.assertEqual(b.activity([shot, cover, cmd], 1), ([(67, order)], [63]))
        self.assertEqual(b.activity([shot, cover, cmd], 2), ([], []))
        for lines in ([cover], [shot.replace("guard_tower", "wall"), cover],
                      [shot, cover.replace("hp=650", "hp=0")], [shot, cover.replace("guard=6", "guard=5")],
                      [shot, cover.replace("tower=7", "tower=5")], [shot, cover.replace("group=3", "group=4")]):
            with self.assertRaises(ValueError):
                b.activity(lines, 1)

    def test_escort_filter_does_not_confirm_a_covered_shot(self):
        prefix = "debugstring EE-AI 24602 p1 next next.print classic_lua "
        skip = prefix + "fort.cover id=1 gun_at=58,54 member=17 target=39 at=64,55 | f=500 w=400"
        cmd = "EE-AI 25000 p1 next next.cmd attack a=34"
        self.assertEqual(b.activity([skip, cmd], 1), ([(25000, "attack a=34")], []))
        volley = prefix + "fort.volley group=1 target=34 type=b_guard_tower_middle"
        cover = prefix + "fort.cover group=1 gun=17 tower=34 hp=10 guard=9"
        self.assertEqual(b.activity([volley, skip, cover, cmd], 1), ([(25000, "attack a=34")], [24602]))
        for bad in (skip.replace(" member=17", ""), cover.replace(" group=1", ""), volley.replace(" target=34", "")):
            with self.assertRaisesRegex(ValueError, "incomplete fort"):
                b.activity([bad], 1)

    def test_first_changed_order_can_be_an_insertion_or_omission(self):
        old = [(1, "move"), (2, "attack")]
        self.assertIsNone(b.difference(old, old))
        for other, ms in ((old[:1], 2), (old + [(3, "move")], 3), ([(1, "attack")], 1),
                          ([(1, "move"), (4, "attack")], 2)):
            self.assertEqual(b.difference(old, other), ms)
            self.assertEqual(b.difference(other, old), ms)


if __name__ == "__main__":
    unittest.main()
