"""Check the observation and rejection paths using small, fully specified fight records."""
from dataclasses import asdict, replace
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import scenarios as s
import score


class RangeTrials(unittest.TestCase):
    def test_counterbattery_setups(self):
        cases = list(s.cases("counterbattery", 910))
        self.assertEqual(len(cases), 36)
        self.assertEqual(len({b.encounter() for b in cases}), 36)
        self.assertEqual({(b.defense.count(s.TOWER), b.defense.count(s.GUN)) for b in cases},
                         {(0, 2), (0, 4), (2, 2), (2, 4)})
        for i in range(0, 36, 9):
            base = cases[i]
            self.assertEqual({b.gun_levels for b in cases[i:i+9]},
                             {(a, d) for a in range(3) for d in range(3)})
            for b in cases[i:i+9]:
                self.assertEqual(replace(b, gun_levels=(0, 0)), base)
                self.assertEqual(s.Battle.read(json.loads(json.dumps(b.record()))), b)
        for value in (1, {}, None, [0], [1, 2.0], [1, True], [3, 0], [0, -1], [0, 0, 0]):
            with self.subTest(levels=value), self.assertRaises(ValueError):
                s.Battle.read(dict(base.record(), gun_levels=value))
        self.assertNotIn("gun_levels", s.siege(910).record())
        for fields in (dict(attack=(s.PIKE,)), dict(defense=(s.TOWER,)), dict(start_epoch=5),
                       dict(range_trial="ready"), dict(defense=(s.GUN, s.TREBUCHET))):
            with self.subTest(fields=fields), self.assertRaises(ValueError):
                replace(base, **fields)

    def test_paid_counterbattery_on_swapped_seats(self):
        case = s.Battle("duel", 5, (s.GUN,), (s.GUN,), seat=2, gun_levels=(2, 1))
        rows, _, live = deployment(case)
        for p in (1, 2):
            rows.append(f"EE-AI 2000 p{p} next next.cmd improve first={p}0 n=1 b=11 result=ok | w=14900 g=9900")
        rows.append("EE-AI 2000 p2 next next.cmd improve first=20 n=1 b=11 result=ok | w=14699 g=9699")
        rows.extend(f"EE-AI {t} p0 sim hash units=2/ab" for t in range(10050, 140500, 10000))
        for p, reach, order in ((1, 805, "defend"), (2, 910, "classic")):
            rows.extend((f"EE-AI 140500 p{p} next next.print battle.duel n=1 range={reach}",
                         f"EE-AI 140500 p{p} next next.print battle.go policy={order}",
                         f"EE-AI 140500 {live(p)}"))
        row = score.trace(rows, case, "match0", 141000)
        self.assertEqual((row["attack_level"], row["defense_level"]), (2, 1))
        self.assertEqual((row["attack_price"], row["defense_price"]), (602, 200))
        for old, new in (("first=20", "first=10"), ("b=11", "b=10"), ("result=ok", "result=refused"),
                         ("w=14699", "w=14700"), ("g=9900", "g=10000"), ("g=9699", "g=bad"),
                         ("range=805", "range=700"), ("duel n=1", "duel n=2"), ("910", "805")):
            with self.subTest(field=old), self.assertRaises(ValueError):
                score.trace([line.replace(old, new) for line in rows], case, "match0", 141000)
        for marker in ("battle.duel", "w=14699"):
            with self.subTest(missing=marker), self.assertRaises(ValueError):
                score.trace([line for line in rows if marker not in line], case, "match0", 141000)

    def test_payment_and_live_stats_at_release(self):
        case = replace(s.siege(1, 1, 1), defense=(s.TOWER,), range_trial="ready", tower_range=True)
        rows, _, live = deployment(case)
        rows.extend(("EE-AI 2000 p1 next next.cmd improve first=11 n=1 b=11 result=ok",
                     "EE-AI 2000 p1 next next.print battle.paid id=11 wood=100 gold=100",
                     "EE-AI 2000 p2 next next.cmd improve first=20 n=1 b=11 result=ok",
                     "EE-AI 2000 p2 next next.print battle.defense id=20 stone=175"))
        rows.extend(f"EE-AI {t} p0 sim hash units=3/ab" for t in range(10050, 65000, 10000))
        rows.extend(("EE-AI 65000 p1 next next.print battle.battery n=1 range=805",
                     "EE-AI 65000 p1 next next.print battle.go policy=classic",
                     f"EE-AI 65000 {live(1)}",
                     "EE-AI 65000 p2 next next.print battle.towers n=1 range=600",
                     "EE-AI 65000 p2 next next.print battle.go policy=defend",
                     f"EE-AI 65000 {live(2)}"))
        row = score.trace(rows, case, "match0", 66000)
        self.assertEqual((row["range_paid_ms"], row["tower_paid_ms"]), (2000, 2000))
        for old, new in (("wood=100", "wood=99"), ("stone=175", "stone=0"),
                         ("range=805", "range=700"), ("range=600", "range=500"),
                         ("first=11", "first=10"), ("result=ok", "result=refused")):
            with self.subTest(field=old), self.assertRaises(ValueError):
                score.trace([s.replace(old, new) for s in rows], case, "match0", 66000)
        for marker in ("battle.paid", "battle.defense", "battle.battery", "battle.towers", "next.cmd improve"):
            with self.subTest(missing=marker), self.assertRaises(ValueError):
                score.trace([line for line in rows if marker not in line], case, "match0", 66000)

    def test_same_escort_price(self):
        cases = list(s.cases("escort-value", 912))
        self.assertEqual(len(cases), 18)
        for i in range(0, 18, 3):
            base, attack, pikes = cases[i:i+3]
            self.assertEqual(replace(attack, range_trial="control"), base)
            self.assertEqual(replace(pikes, range_trial="control", attack=pikes.attack[:-2]), base)
            self.assertEqual(s.cost(pikes.attack) - s.cost(base.attack), 120)

    def test_matched_batteries(self):
        cases = list(s.cases("battery-range", 910))
        self.assertEqual(len(cases), 24)
        towers = list(s.cases("tower-range", 910))
        self.assertEqual([replace(b, tower_range=True) for b in cases], towers)
        self.assertEqual(s.Battle.read(json.loads(json.dumps(towers[0].record()))), towers[0])
        with self.assertRaises(ValueError):
            replace(s.siege(910), tower_range=True)
        self.assertEqual(len({b.encounter() for b in cases}), 24)
        for offset in range(0, 24, 4):
            control, ready, late, extra = cases[offset:offset+4]
            self.assertEqual(replace(ready, range_trial="control"), control)
            self.assertEqual(replace(late, range_trial="control"), control)
            self.assertEqual(replace(extra, range_trial="control", attack=extra.attack[1:]), control)
            self.assertEqual(s.cost(extra.attack) - s.cost(control.attack), 300)
            for case in cases[offset:offset+4]:
                self.assertEqual(s.Battle.read(json.loads(json.dumps(case.record()))), case)
                self.assertEqual(case.range_trial, case.settings()["range_trial"])
        self.assertNotIn("range_trial", s.siege(910).record())
        with self.assertRaises(ValueError):
            replace(ready, attack=(s.PIKE,))
        with self.assertRaises(ValueError):
            replace(extra, range_trial="ready", start_epoch=5)


def deployment(case):
    token = case.settings()["token"]
    rows = ["EE-AI 50 p0 sim hash pt=15 units=2/ab rng=cd"]
    for p in (1, 2):
        rows.extend((f"EE-AI 50 p{p} next next.script name=match0",
                     f"EE-AI 50 p{p} cp start cheats=none cheating=0 cost100=100 engine=match0 "
                     f"difficulty=1 personality=balanced",
                     f"EE-AI 50 p{p} next next.print battle.site x=40 y=50 dx=1 dy=0 token={token}"))
    roster = {1: [], 2: []}
    for p, u, x, y in case.slots():
        cls = s.objects()[u]
        hp, reach = int(cls["mHitPoints"]), round(100*float(cls["mRange"]))
        uid = p*10 + len(roster[p])
        rows.append(f"EE-AI 2000 p{p} next next.print battle.unit id={uid} type={u} x={40+x} y={50+y} "
                    f"hp={hp} max={hp} range={reach} attack={cls['mAttack']}")
        roster[p].append(f"{uid}:{hp}:{40+x}:{50+y}")

    def live(p):
        return f"p{p} next next.print battle.live total={len(roster[p])} units={','.join(roster[p])}"

    return rows, roster, live


def example(extra=()):
    case = s.Battle("duel", 1, (s.PIKE,), (s.HORSE,) + extra, response="classic")
    rows, roster, live = deployment(case)
    for p in (1, 2):
        rows.extend((f"EE-AI 3300 p{p} next next.print battle.go policy=classic", f"EE-AI 3300 {live(p)}"))
    roster[2].pop(0)
    rows.extend(("debugstring EE-AI 3400 p1 next next.cmd attack n=1 a=20 result=ok | f=500",
                 "EE-AI 4000 p1 combat hit source=10 victim=20 owner=2 hp=70",
                 f"EE-AI 4100 p2 cp unit.death id=20 unit={s.HORSE} last=10",
                 f"EE-AI 8500 {live(1)}", f"EE-AI 8500 {live(2)}",
                 "EE-AI 10100 p0 sim hash pt=40 units=1/ab rng=cd"))
    return case, rows


def delayed(worker=False):
    front = "citizen" if worker else s.HORSE
    case = s.Battle("siege", 1, (s.GUN,), (s.TOWER, front, s.HORSE),
                    response="hunt", arrivals=(0, 6), repair=worker)
    token = case.settings()["token"]
    rows = ["EE-AI 50 p0 sim hash units=2/ab"]
    for p in (1, 2):
        rows.extend((f"EE-AI 50 p{p} next next.script name=match0",
                     f"EE-AI 50 p{p} cp start cheats=none cheating=0 cost100=100 engine=match0 "
                     f"difficulty=1 personality=balanced",
                     f"EE-AI 50 p{p} next next.print battle.site x=40 y=50 dx=1 dy=0 token={token}"))
    roster, later = {1: [], 2: []}, []
    for uid, (p, u, x, y, due) in enumerate(case.deployment(), 10):
        cls = s.objects()[u]
        hp, reach = int(cls["mHitPoints"]), round(100*float(cls["mRange"]))
        records = later if due else rows
        stamp = 7100 if due else 2000
        # Use the observed Bronze German crew after civilization and age upgrades.
        maximum, attack = hp, cls["mAttack"]
        if u == "citizen":
            hp, maximum, attack = 130, 129, 8
        records.append(f"EE-AI {stamp} p{p} next next.print battle.unit id={uid} type={u} x={40+x} y={50+y} "
                       f"hp={hp} max={maximum} range={reach} attack={attack}" + (" due=6000" if due else ""))
        roster[p].append(f"{uid}:{hp}:{40+x}:{50+y}")

    def pulse(stamp, p, ids):
        return f"EE-AI {stamp} p{p} next next.print battle.live total={len(ids)} units={','.join(ids)}"

    rows.extend(["EE-AI 3300 p1 next next.print battle.go policy=classic", pulse(3300,1,roster[1]),
                 "EE-AI 3300 p2 next next.print battle.go policy=hunt", pulse(3300,2,roster[2][:2]),
                 "EE-AI 4200 p1 combat hit source=10 victim=12 owner=2 hp=40",
                 f"EE-AI 4200 p2 cp unit.death id=12 unit={s.HORSE} last=10", *later,
                 "EE-AI 7200 p2 next next.cmd attack n=1 first=13 a=10 result=ok",
                 "EE-AI 7200 p2 next next.print classic_lua siege.respond target=10 type=gun_siege04_catapult "
                 "sent=1 cavalry=1 selected=1 continuing=0 eligible=1",
                 pulse(8400,1,roster[1]), pulse(8400,2,roster[2][::2]), "EE-AI 10100 p0 sim hash units=3/ab"])
    if worker:
        index = next(i for i, row in enumerate(rows) if "4200 p1" in row)
        rows[index:index+2] = [
            "EE-AI 3400 p1 combat hit source=10 victim=11 owner=2 hp=100",
            "EE-AI 4000 p2 next next.cmd repair n=1 first=12 a=11 result=ok",
            "EE-AI 4000 p2 next next.print battle.repair tower=11 hp=1350 n=1",
            "EE-AI 4200 p1 combat hit source=10 victim=12 owner=2 hp=130",
            "EE-AI 4200 p2 next next.death id=12 unit=citizen killer=1:gun_siege04_catapult:s",
        ]
    return case, rows


class Encounter(unittest.TestCase):
    def test_repair_marker_requires_a_worker_order_and_civilian_losses_are_separate(self):
        b, lines = delayed(worker=True)
        result = score.trace(lines, b, "match0", 11000)
        self.assertEqual((result["crew"], result["repair_orders"], result["crew_lost"]), (1, 1, 1))
        self.assertEqual((result["guards"], result["guards_lost"], result["military_net"]), (1, 0, 0))
        self.assertEqual((result["restored_min"], result["total_net"]), (0, s.cost(["citizen"])))
        for old, new in (("first=12", "first=11"), ("a=11 result=ok", "a=11 result=fail"),
                         ("tower=11", "tower=12"), ("hp=1350", "hp=0"),
                         ("4200 p1", "4190 p1"), ("unit=citizen", "unit=rider")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                score.trace([row.replace(old, new) for row in lines], b, "match0", 11000)
        with self.assertRaises(ValueError):
            score.trace([line for line in lines if "battle.repair" not in line], b, "match0", 11000)

    def test_reinforcement_after_initial_guard_dies(self):
        b, lines = delayed()
        result = score.trace(lines, b, "match0", 11000)
        self.assertEqual((result["guards"], result["guards_lost"], result["counter_orders"]), (2, 1, 1))
        fixture = "\n".join(lines)
        for old, new in [("due=6000", "due=6100"), ("7100 p2", "9300 p2"), ("7100 p2","5000 p2"),
                         (" due=6000", ""), ("n=1 first=13","n=2 first=13"),
                         ("continuing=0","continuing=1"), ("next.cmd attack", "next.cmd move"),
                         ("first=13 a=10", "first=13 a=11")]:
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                score.trace(fixture.replace(old, new).splitlines(), b, "match0", 11000)
        with self.assertRaises(ValueError):
            score.trace([line for line in lines if "due=" not in line], b, "match0", 11000)

    def test_town_hp_includes_only_upgrades_before_starting_epoch(self):
        self.assertEqual([score.max_hp(s.BARRACKS, era) for era in range(3, 9)],
                         [1500, 2250, 2250, 2250, 2250, 3000])
        for cls in (*s.WALLS, *s.TOWERS, *s.GUNS):
            self.assertEqual(score.max_hp(cls, 8), int(s.objects()[cls]["mHitPoints"]))

    def test_beyond_wall_counts_unique_attackers_in_both_directions_only_during_fight(self):
        for facing in (1,-1):
            b = s.Battle("wall", 2, (s.PIKE, s.GUN), (s.WALL, s.BOW), seat=2, facing=facing)
            line = 50 + facing*9
            roster = {1:(2,s.PIKE,39,50), 2:(2,s.GUN,41,50), 3:(1,s.WALL,40,line), 4:(1,s.BOW,42,50)}
            samples = [(10,[(1,80,40,line), (4,80,42,line+facing)]),
                       (20,[(1,50,41,line+facing)]), (25,[(1,50,41,line+facing)]),
                       (31,[(2,20,39,line+facing)])]
            result = score.crossings(b,(40,50,0,1),roster,samples,30)
            self.assertEqual(result,dict(beyond_wall=1, beyond_count=1, beyond_guns=0, beyond_ms=20))
            self.assertEqual(score.crossings(b,(40,50,0,1),roster,samples,31)["beyond_guns"],1)
            del roster[3]
            self.assertEqual(score.crossings(b,(40,50,0,1),roster,samples,31)["beyond_wall"],0)

    def test_herds_must_not_spawn_even_if_they_never_attack(self):
        case, lines = example()
        lines[0] = lines[0].replace("units=2/", "units=4/")
        with self.assertRaisesRegex(ValueError, "two capitals"):
            score.trace(lines, case, "match0", 11000)

    def test_animal_damage_or_outside_kill_invalidates_the_engagement(self):
        case, lines = example()
        for attack in ("EE-AI 4050 p0 combat hit source=14 victim=20 owner=2 hp=10",
                       "EE-AI 4050 p2 combat hit source=20 victim=14 owner=0 hp=10"):
            with self.assertRaisesRegex(ValueError, "other units"):
                score.trace(lines[:-4] + [attack] + lines[-4:], case, "match0", 11000)
        for killer, reason in (("last=14", "outside killer"),
                               ("last=14 killer=0:res_tiger:a", "other units")):
            with self.assertRaisesRegex(ValueError, reason):
                score.trace([s.replace("last=10", killer) for s in lines], case, "match0", 11000)

    def test_only_roster_losses_and_actual_damage_count(self):
        case, lines = example()
        r = score.trace(lines, case, "match0", 11000)
        self.assertEqual((r["first_order"], r["first_hit"], r["clear_ms"]), (3400, 4000, 4100))
        self.assertEqual((r["outcome"], r["dealt"], r["military_net"]), ("clear", 70, 120))
        self.assertEqual((r["stopped"], r["riders_hit"], r["checks"]), (1, 0, 2))
        self.assertEqual(r, score.trace(iter(lines), case, "match0", 11000))

    def test_friendly_damage_needs_a_matching_death_and_does_not_credit_the_enemy(self):
        case, rows = example(("gun_spear04_stone_thrower",))
        text = "\n".join(rows)
        shot = "p2 combat own_hit source=21 victim=20 owner=2 hp=4 lethal="
        text = text.replace("EE-AI 4100 p2 cp", f"EE-AI 3700 {shot}0\nEE-AI 4100 {shot}1\nEE-AI 4100 p2 cp")

        def read(src):
            return score.trace(src.splitlines(), case, "match0", 11000)

        for last in (0, 10):
            r = read(text.replace("last=10", f"last={last}"))
            self.assertEqual((r["first_hit"], r["dealt"], r["received"]), (4000, 70, 0))
            self.assertEqual((r["defense_damage"], r["defense_lethal"], r["own_damage"]), (8, 1, 0))
            self.assertEqual((r["guards_lost"], r["military_net"]), (1, 120))
        self_hit = text.replace("source=21 victim=20", "source=21 victim=21", 1)
        self.assertEqual(read(self_hit)["defense_damage"], 8)
        for old, new in (("last=10", "last=95"), ("4100 p2 cp", "4101 p2 cp"),
                         ("owner=2 hp=4", "owner=1 hp=4"), ("source=21", "source=22"),
                         ("lethal=1", "lethal=-1"), ("lethal=0", "lethal=1"),
                         ("source=21 victim=20", "source=20 victim=21"), ("own_hit", "hit"),
                         ("source=21 victim=20", "source=21 victim=21")):
            with self.subTest(old=old, new=new), self.assertRaises(ValueError):
                read(text.replace(old, new))

    def test_bad_records_fail(self):
        case, rows = example()
        text = "\n".join(rows)
        for old, new in (("token=", "token=bad"), ("x=40", "x=41"), ("x=33", "x=34"), ("name=match0","name=match1"),
                         ("cost100=100", "cost100=80"), ("attack=", "attack=9"), ("range=", "range=4"),
                         ("id=20 type=", "id=10 type="), ("policy=classic","policy=rush"), ("3300 p1","2600 p1"),
                         ("total=1","total=2"), ("total=0 units=", "total=1 units=20:20:47:50"),
                         ("p2 cp unit.death", "p1 cp unit.death"), ("owner=2", "owner=1"),
                         ("victim=20","victim=30"), ("source=10", "source=22"), ("hp=70", "hp=0"),
                         ("8500 p1", "9950 p1"), ("10100 p0", "21000 p0")):
            self.assertIn(old, text)
            with self.subTest(mutation=old), self.assertRaises(ValueError):
                score.trace(text.replace(old, new, 1).splitlines(), case, "match0", 11000)
        for corrupt in (rows[1], rows[-4], "next.error test", "budget exceeded", "EE-AI 9900 p1 next next.print battle.skip"):
            with self.subTest(corrupt=corrupt), self.assertRaises(ValueError):
                score.trace(rows+[corrupt], case, "match0", 11000)
        with self.assertRaisesRegex(ValueError, "pulse"):
            score.trace(rows[:-3], case, "match0", 11000)

    def test_wrong_side_or_unapproved_siege_call_fails(self):
        case, lines = example()
        with self.assertRaisesRegex(ValueError,"militia activation"):
            score.trace(lines+["EE-AI 10900 p1 next next.print classic_lua siege.respond cavalry=2"],
                        case, "match0", 11000)

    def test_formation_needs_live_mounted_orders_and_relaunch_counts_once(self):
        base, rows = example()
        case = replace(base, response="trial")
        rows = [line.replace(base.settings()["token"], case.settings()["token"])
                .replace("policy=classic", "policy=trial") if " p2 " in line
                else line.replace(base.settings()["token"], case.settings()["token"]) for line in rows]
        prefix = "EE-AI 3500 p2 next "
        move = prefix+"next.cmd move n=1 first=20 result=ok"
        form = prefix+"next.print classic_lua siege.form enemy=3 guard=5 sent=1"
        i = rows.index("EE-AI 4000 p1 combat hit source=10 victim=20 owner=2 hp=70")

        def record(*markers):
            return score.trace(rows[:i]+list(markers)+rows[i:], case, "match0", 11000)

        r = record(move, form, move.replace("3500","3800"), form.replace("3500","3800"))
        self.assertEqual((r["formations"],r["formation_orders"],r["launched"],r["sides_used"]), (2,2,1,0))
        for orders in ((form,), (move,form,form), (move.replace("20","10"),form),
                       (move,move,form.replace("sent=1","sent=2")), (move.replace("ok","failed"),form)):
            with self.subTest(orders=orders), self.assertRaisesRegex(ValueError, "matching rider"):
                record(*orders)

    def test_pulse_accounts_for_all_units_once_even_across_chunks(self):
        roster = {k:(2, s.BOW, 1, k) for k in range(13)}
        def parts(a):
            def batch(ids):
                return ",".join(f"{k}:1:2:3" for k in ids)
            return [batch(range(10)), batch(a)]
        score.heartbeat(12, parts([10,11]), 2, roster, {12}, 3)
        for other in ([10], [9,10], [10,12], [10,10]):
            with self.assertRaises(ValueError):
                score.heartbeat(12, parts(other), 2, roster, {12}, 3)

    def test_walls_are_not_a_goal_and_rear_damage_is_separate(self):
        case = s.Battle("siege", 2, (s.GUN,), (s.TOWER,s.WALL,s.BARRACKS))
        roster = {1:(1,s.GUN), 2:(2,s.TOWER), 3:(2,s.WALL), 4:(2,s.BARRACKS)}
        hits = [(5000,1,2,25), (6000,1,3,10), (7000,1,4,20)]
        deaths = {2:(5000,1), 3:(6000,1)}
        r = score.summarize(case, roster, hits, deaths, [], 8000)
        self.assertEqual((r["outcome"], r["clear_ms"], r["breach_ms"], r["rear_ms"]), ("clear",5000,6000,None))
        self.assertEqual((r["gun_to_tower"],r["gun_to_wall"],r["rear_damage"]), (25,10,20))
        self.assertEqual(r["gun_to_rear"], 20)
        mixed = score.summarize(s.Battle("siege", 2, (s.GUN,s.PIKE), case.defense),
                                roster | {5:(1,s.PIKE)}, hits+[(7010,5,4,9)], deaths, [], 8000)
        self.assertEqual((mixed["gun_to_rear"], mixed["rear_damage"]), (20, 29))
        self.assertEqual((r["total_net"], r["military_net"]), (185,0))
        with self.assertRaisesRegex(ValueError, "other units"):
            score.summarize(case, roster, hits, deaths, [6500], 8000)

    def test_in_flight_projectile_can_make_a_mutual_loss_but_a_later_town_cannot(self):
        case, _ = example()
        roster = {1:(1,s.PIKE), 2:(2,s.HORSE)}
        def check(killer):
            return score.summarize(case, roster, [], {1:(6000,killer), 2:(5000,1)}, [5600], 8000)
        self.assertEqual(check(2)["outcome"], "mutual")
        self.assertEqual(check(2)["military_net"], 60)
        self.assertEqual(check(99)["outcome"], "clear")
        self.assertEqual(check(99)["military_net"], 120)

    def test_rider_contact_is_unique_and_interception_is_time_ordered(self):
        case = s.Battle("test", 1, (s.GUN, s.PIKE), (s.HORSE,)*3)
        roster = {1:(1,s.GUN), 2:(1,s.PIKE), **{k:(2,s.HORSE) for k in (3,4,5)}}
        hits = [(4,2,3,1), (6,3,1,2), (7,3,1,1), (8,4,1,1), (9,2,4,1)]
        r = score.rider_metrics(case, roster, hits, {5:(10,2)}, {3:(5,1), 4:(5,-1)})
        self.assertEqual((r["riders_hit"],r["wing_hit"],r["stopped"],r["hit_first"]), (2,2,1,1))
        self.assertEqual((r["first_gun_hit_ms"],r["sides_used"],r["already_hit"]), (6,2,1))
        self.assertEqual(score.rider_metrics(case, roster, hits, {}, {3:(9,None)})["wing_hit"], 0)
        with self.assertRaises(ValueError):
            score.rider_metrics(case, roster, hits, {}, {2:(3,1)})

    def test_repeated_and_control_treatment_cases_have_checks(self):
        case, _ = example()
        with TemporaryDirectory() as d:
            root = Path(d)
            arena = {"Plains.rmv": "abc", "Plains Small.rmv": "def", "Tourney Common Initial Units.rmv": "ghi"}
            (root/"setup.json").write_text(json.dumps(dict(seconds=30, arena=arena)))
            (root/"elapsed.json").write_text('{"games":2}')
            first = dict(initial="a", replay="b")
            (root/"cases.json").write_text(json.dumps([case.record(), replace(case, start_epoch=5).record()]))
            with patch.object(score, "score_one", side_effect=[first,dict(initial="z", replay="b")]):
                self.assertEqual(len(score.score(root, quiet=True)), 2)
            for twin, other, reason in ((case, dict(initial="a", replay="c"), "non-repeatable"),
                                        (replace(case,order="rush"), dict(initial="z", replay="b"), "different initial")):
                (root/"cases.json").write_text(json.dumps([asdict(case), asdict(twin)]))
                with patch.object(score, "score_one", side_effect=[first,other]), self.assertRaisesRegex(ValueError,reason):
                    score.score(root)


if __name__ == "__main__":
    unittest.main()
