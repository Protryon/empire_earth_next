"""Trace accepted pullbacks separately from a group's attempts and a second gun."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_withdraw as follow
import copper_shelter as shelter


def event(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} {body}"


def incoming(t, who=4, hp=40):
    return event(t, f"combat hit source=91 victim={who} owner=1 hp={hp}", 2)


def move(t=1000, first=4, x=7):
    return [event(t, f"next next.cmd move n=1 a={x} b=2 ids=feed first={first} result=ok"),
            event(t, "next next.print classic_lua fort.withdraw group=2 gun=6 hit=4 target=91 n=1 at=7,2")]


class Pullback(unittest.TestCase):
    def test_support_after_a_shared_move_requires_the_same_opening(self):
        a = dict(seed=1, seat=1, offset=0, policy="initial", sample_ms=62000, withdrawals=1)
        b = dict(a, policy="help", order_ms=2000)
        first = [incoming(500), *move()]

        def compare(second, trial=b):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=(first, second)):
                return list(follow.paired_hits([a, trial], [Path("a"), Path("b")], shared=True, fire=True))

        both = compare(first + [incoming(3000, who=5)])
        self.assertEqual([x["other_hp_60"] for x in both], [0, 40])
        self.assertEqual(len(compare(first, dict(b, order_ms=""))), 2)
        with self.assertRaisesRegex(ValueError, "battle changed"):
            compare([incoming(500), incoming(700, who=7), *move()])
        with self.assertRaisesRegex(ValueError, "same named"):
            compare([incoming(500), *move(first=7)])
        with self.assertRaisesRegex(ValueError, "first change"):
            compare(first, dict(b, tick_ms=900))

    def test_dodging_a_shot_can_transfer_fire_to_another_soldier_or_the_gun(self):
        attacks = {("9", "4"): [(500, 75), (1200, 50)], ("9", "8"): [(1300, 10), (1700, 20)],
                   ("9", "2"): [(9000, 70)], ("1", "9"): [(3000, 101)], ("2", "9"): [(60000, 300)],
                   ("9", "6"): [(61000, 60)], ("12", "8"): [(8000, 78)]}
        call = dict(hit="4", target="9", gun="2")
        out = follow.redirected(attacks, 1000, call, 90000)
        self.assertEqual((out["tower_first_ms"], out["other_first_ms"], out["other_victims"]), (200, 300, 2))
        self.assertEqual((out["tower_hp_8"], out["other_hp_8"], out["gun_from_tower"]), (80, 30, 70))
        self.assertEqual((out["tower_hp_60"], out["other_hp_60"], out["all_on_tower"]), (150, 100, 401))
        self.assertEqual(follow.redirected(attacks, 1000, call, 9000)["gun_from_tower"], 0)

    def test_later_tower_losses_are_separate_and_reconcile_to_the_game(self):
        def death(ms):
            return event(ms, f"cp unit.death id={ms} unit=inf04_phalanx killer=2:b_guard_tower_a:t last=9")

        a = dict(seed=1, seat=1, offset=0, policy="original", sample_ms=700000, fallen=3, fallen_workers=0)
        b = dict(a, policy="pull", fallen=2, order_ms=1000)
        base = [death(10), death(60999), death(61000), death(700000)]

        def compare(right, other=b):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=(base, right)):
                return list(follow.tower_deaths([a, other], [Path("a"), Path("b")]))

        pulse = [death(10), death(601000)]
        self.assertEqual([x["before_seconds"] for x in compare(pulse)], ["60", "180", "later"])
        with self.assertRaisesRegex(ValueError, "before the change"):
            compare([death(20), death(601000)])
        with self.assertRaisesRegex(ValueError, "unexpected casualties"):
            compare(pulse, dict(b, fallen_workers=1))

    def test_exact_shelter_observation_recovers_a_withheld_order(self):
        a = dict(seed=1, seat=1, offset=0, policy="scopepost", sample_ms=62000, withdrawals=0)
        b = dict(a, policy="safeplant", order_ms=1000, tick_ms=1060)
        p = dict(b, ticks=1, events=3, covered=1, hit="4", gun="6", target="91",
                 group="2", incoming="91", ms=1000)

        def compare(*probes):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=([incoming(500), incoming(1050)],
                                                                            [incoming(500)])):
                return list(follow.paired_hits([a, b], [Path("a"), Path("b")], holds=shelter.holds(probes)))

        base, saved = compare(p)
        self.assertEqual((base["sheltered"], base["early"], saved["early"], saved["ordered"],
                          saved["sheltered"], saved["response"]), (0, 40, 0, 0, 1, "hold"))
        for bad in (dict(p, ms=999), dict(p, policy="standoff"), dict(p, events=0),
                    dict(p, incoming="93"), dict(p, covered=0), dict(p, seat=2)):
            with self.assertRaises(ValueError):
                compare(bad)
        with self.assertRaisesRegex(ValueError, "one verified soldier"):
            compare(p, p)

    def test_preemptive_move_needs_no_prior_hit_but_must_be_the_first_change(self):
        a = dict(seed=1, seat=1, offset=0, policy="original", sample_ms=62000)
        b = dict(a, policy="back", order_ms=1000)
        trial = [x.replace("fort.withdraw ", "fort.preempt ") for x in move()]

        def compare(extra):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=([incoming(1200)], extra+trial)):
                return list(follow.paired_hits([a, b], [Path("a"), Path("b")], "preempt"))

        base, alt = compare([])
        self.assertEqual((base["trigger_ms"], base["incoming"], base["early"], alt["early"]), (None, None, 40, 0))
        for bad in (move(first=9)[:1], move(x=8)[:1], ["earlier command"]):
            with self.assertRaisesRegex(ValueError, "first changed event"):
                compare(bad)

    def test_guesses_need_a_unique_shooter_at_the_exact_time(self):
        orders = [x.replace("fort.withdraw ", "fort.estimate hit_ms=850 ") for x in move()]
        other = incoming(850).replace("source=91", "source=81")
        for strikes, sources, right in (([incoming(850)], "91", 1), ([incoming(851)], "", 0),
                                        ([other], "81", 0), ([other, incoming(850)], "81,91", 0)):
            row, = follow.follow(strikes+orders, 1, 5000, "estimate")
            self.assertEqual((row["sources"], row["correct"]), (sources, right))

    def test_distant_support_ignores_a_prior_local_withdrawal(self):
        old = move()
        extra = [x.replace("fort.withdraw ", "fort.distant ") for x in move(2000)]
        self.assertEqual(follow.trace(old+extra, 1, 3000)[0][0][0], 1000)
        calls = follow.trace(old+extra, 1, 3000, "fort.distant ")[0]
        self.assertEqual([ms for ms, _, _ in calls], [2000])

    def test_first_withdrawal_follows_the_same_escort_in_both_games(self):
        a = dict(seed=1, seat=1, offset=0, policy="original", sample_ms=62000, withdrawals=0)
        b = dict(a, policy="pull", withdrawals=2, order_ms=1000, tick_ms=1100)
        control = [incoming(500), incoming(1001, hp=5),
                   event(1002, "combat hit source=82 victim=4 owner=1 hp=18", 2),
                   event(1010, "cp unit.death id=4 killer=2:archer:s")]
        trial = [incoming(500), *move(), incoming(9999, hp=8), *move(10000),
                 event(61000, "cp unit.death id=6 killer=2:archer:s")]

        def compare(one, two, original=control, changed=trial):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=(original, changed)):
                return list(follow.paired_hits([one, two], [Path("a"), Path("b")]))

        base, pull = compare(a, b)
        self.assertEqual((base["incoming"], base["ordered"], base["named"]), (40, 0, 1))
        self.assertEqual((base["all_damage"], base["early"], base["dead"]), (23, 5, 1))
        self.assertEqual((pull["ordered"], pull["later"], pull["repeat"], pull["gun_dead"]), (1, 8, 1, 0))
        self.assertEqual(compare(dict(a, policy="pull", withdrawals=2),
                                 dict(b, policy="original", withdrawals=0), trial, control), [pull, base])
        self.assertFalse(compare(a, dict(a, policy="trial"), [], []))
        for mismatch in (dict(b, order_ms=999), dict(b, tick_ms=998), dict(b, opponent_ms=900),
                         dict(b, withdrawals=1), dict(b, sample_ms=61000), dict(b, withdrawals=0)):
            with self.assertRaises(ValueError):
                compare(a, mismatch)
        with self.assertRaisesRegex(ValueError, "same incoming"):
            compare(a, b, [incoming(501)])
        with self.assertRaisesRegex(ValueError, "participant missing"):
            compare(a, b, [incoming(500), event(800, "cp unit.death id=6 killer=2:archer:s")])

    def test_pair_begins_at_the_same_order_and_keeps_the_same_roster(self):
        log = [event(100, "next next.print group id=8 task=attack units=2"),
               event(100, "next next.print group.roster id=8 units=6,4")]
        other = log + [event(300, "next next.print classic_lua fort.reform group=8 gun=6 target=91 towers=2 foes=5"),
                       event(350, "next next.print group id=80 task=attack state=moving"),
                       event(400, "next next.print group id=8 task=defend state=arrived"),
                       event(600, "next next.print group id=8 task=attack state=moving"),
                       event(800, "next next.print classic_lua fort.volley group=8 target=91 type=b_guard_tower_a")]
        a = dict(seed=1, seat=1, offset=0, policy="original", sample_ms=850)
        b = dict(a, policy="test", order_ms=300, tick_ms=305)

        def compare(trial, control=log):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=(control, other)), \
                    patch.object(follow.cf.escort.exchange, "prices", return_value={}):
                return list(follow.paired_reforms([a, trial], [Path("a"), Path("b")]))

        source, pilot = compare(b)
        self.assertEqual((source["tracked"], source["follow_ms"], source["home_ms"]), (2, 550, None))
        self.assertEqual((pilot["home_ms"], pilot["attack_ms"], pilot["volley_ms"]), (400, 600, 800))
        for mismatch in (dict(b, order_ms=299), dict(b, tick_ms=180), dict(b, offset=1)):
            with self.assertRaises(ValueError):
                compare(mismatch)
        with self.assertRaisesRegex(ValueError, "same soldiers"):
            compare(b, [line.replace("6,4", "6,7") for line in log])

    def test_only_named_escort_and_paired_gun_inside_observation_window(self):
        lines = [incoming(100), *move(), incoming(1300, who=3), incoming(8999, hp=5),
                 incoming(9000, hp=3), event(9700, "combat hit source=7 victim=91 owner=2 hp=25"),
                 event(9800, "combat hit source=6 victim=91 owner=2 hp=80"),
                 event(9801, "combat hit source=6 victim=92 owner=2 hp=10"),
                 event(10001, "cp building.lost id=91 unit=b_guard_tower_middle built=1 last=6", 2),
                 event(61000, "cp unit.death id=4 killer=2:archer:s")]
        r, = follow.follow(lines, 1, 80000)
        self.assertEqual((r["named"], r["ms"], r["follow_ms"], r["trigger_ms"]), (1, 1000, 60000, 100))
        self.assertEqual((r["early"], r["later"], r["dead"]), (5, 3, 0))
        self.assertEqual((r["reply_ms"], r["reply_damage"], r["cleared"], r["by_gun"]), (8800, 80, 1, 1))

    def test_one_missed_strategy_sample_needs_the_same_next_control_roster(self):
        def roster(at, ids):
            return [event(at, "next next.print group id=8 task=attack units=2 state=fighting"),
                    event(at, f"next next.print group.roster id=8 units={ids}")]

        log = roster(100, "6,4")
        change = event(52000, "next next.print classic_lua fort.rally group=8 gun=6 target=91 towers=2 foes=5")
        a = dict(seed=1, seat=1, offset=0, policy="a", sample_ms=85000)
        b = dict(a, policy="b", order_ms=52000)

        def compare(extra):
            with patch.object(follow.cf.audit.LOG, "path_lines", side_effect=(log+extra, log+[change])), \
                    patch.object(follow.cf.escort.exchange, "prices", return_value={}):
                return list(follow.paired_reforms([a, b], [Path("a"), Path("b")]))

        source, trial = compare(roster(60200, "4,6"))
        self.assertEqual((source["tracked"], trial["roster_ms"]), (2, 100))
        for other in ([], roster(72100, "6,4"), roster(60000, "6,7")):
            with self.assertRaises(ValueError):
                compare(other)

    def test_do_not_infer_a_move_or_the_tower_hit(self):
        for lines in ([incoming(100), *move(x=9)], [incoming(100, who=6), *move()]):
            with self.assertRaises(ValueError):
                list(follow.follow(lines, 1, 3000))

    def test_use_only_the_first_named_order_before_the_cutoff(self):
        lines = [incoming(100), *move(first=8), incoming(1500), *move(1999),
                 incoming(3000), *move(3222), event(4021, "cp unit.death id=6 killer=2:archer:s"),
                 event(4060, "cp unit.death id=4 killer=2:sword:s")]
        game = dict(seed=1, seat=1, offset=0, policy="test", sample_ms=4060, withdrawals=3, withdrawn=3)
        with patch.object(follow.cf.audit.LOG, "path_lines", return_value=lines):
            report, = follow.report([game], [Path("a"), Path("b")])
            self.assertEqual((report["ms"], report["repeat"], report["follow_ms"]), (1999, 1, 2061))
            self.assertEqual((report["dead"], report["gun_dead"]), (0, 1))
            with self.assertRaisesRegex(ValueError, "count changed"):
                list(follow.report([dict(game, withdrawals=2)], [Path("a"), Path("b")]))
            with self.assertRaisesRegex(ValueError, "duplicate"):
                list(follow.report([game, game], [Path("a"), Path("b")]))


if __name__ == "__main__":
    unittest.main()
