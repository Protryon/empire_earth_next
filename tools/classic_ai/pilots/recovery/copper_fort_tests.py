"""Placement, reserve and casualty accounting for the wall pilots."""
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fort as fort
import copper_gate_posts as gates
import copper_guns as guns
from playtest_pressure_tests import command, message


class Gates(unittest.TestCase):
    def test_allow_a_second_gun_only_with_the_tested_delay_and_army(self):
        pair = dict(owned="1", army="64")
        self.assertEqual(fort.battery_delay(pair, False, 60000), 60000)
        self.assertEqual(fort.battery_delay(pair, False, 300000), 300000)
        self.assertEqual(fort.battery_delay(dict(pair, owned="0"), False, 60000), 300000)
        for invalid in (dict(pair, army="63"), dict(pair, owned="2"), dict(army="64"),
                        dict(pair, standing="0")):
            with self.assertRaises(ValueError):
                fort.battery_delay(invalid, False, 60000)
        for delay in (None, 1):
            with self.assertRaises(ValueError):
                fort.battery_delay(pair, False, delay)
        self.assertEqual(fort.battery_delay(dict(standing="1"), True, None), 45000)

    def test_guarded_wall_comparison_keeps_observer_and_orders_separate(self):
        self.assertEqual(fort.policies("gatewatch", True, False), ("fundgate", fort.ESCORT))
        self.assertEqual(fort.policies("gatewatch", True, True), ("fortwatch", fort.ESCORT))
        self.assertEqual(fort.policies("gatewatch", False, True), ("home", fort.ESCORT))
        self.assertEqual(fort.policies("fundgate", True, False), ("fortwatch", None))
        self.assertEqual(fort.policies("watchgap", True, True), ("fortwatch", fort.ESCORT))
        self.assertEqual(fort.policies("staygoal", False, False), ("fundview", fort.ESCORT))
        self.assertEqual(fort.policies("readyfire", True, False), ("readygun", fort.ESCORT))
        self.assertEqual(fort.policies("readyfire", False, True), ("home", fort.ESCORT))
        with self.assertRaises(ValueError):
            fort.policies("fundview", True, True)

    def test_mix_requires_valid_credit_and_slot_count(self):
        d = "fort.mix why=allocated first=gun_siege04_catapult ready=1 picks=23 guns=2 limit=3"
        def mix(detail):
            return list(fort.responses([message(20, detail)], 3, "fort.mix"))
        self.assertEqual(mix(d)[0]["guns"], "2")
        for a, b in (("ready=1", "ready=0"), ("limit=3", "limit=1"),
                     ("gun_siege04_catapult", "spearman"), ("picks=23", "picks=1")):
            with self.assertRaises(ValueError):
                mix(d.replace(a, b))

    def test_plan_change_without_any_new_simulation_orders(self):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = [SimpleNamespace(path=Path(tmp)/s, seed=121, seat=1) for s in ("test", "base")]
            for run in a, b:
                run.path.mkdir()
                (run.path/"ticks").write_text("same")
                (run.path/"game.log").write_text("EE-AI 4 p1 next next.print classic_lua demand iron=2\n")
            def add(s):
                (a.path/"game.log").write_text((b.path/"game.log").read_text()+s+"\n")
            later = "EE-AI 6 p1 next next.print classic_lua demand iron=3"
            add(later)
            fort.check_plan_only(a, b, 6)
            for line in (later.replace("p1", "p2"), later.replace("6 ", "5 "),
                         later.replace("next.print", "next.cmd"), "EE-GAME 50 chat note"):
                add(line)
                with self.assertRaises(ValueError):
                    fort.check_plan_only(a, b, 6)
            add(later)
            (a.path/"ticks").write_text("other")
            with self.assertRaises(ValueError):
                fort.check_plan_only(a, b, 6)

    def test_escort_links_and_radius(self):
        def check(detail):
            return list(fort.responses([message(80, detail)], 3, fort.ESCORT))
        hit = "fort.rescue group=10 gun=2 target=8 at=7,10 near=7,19"
        self.assertEqual(check(hit)[0]["label"], "fort.rescue")
        for row in (hit.replace("19", "20"), hit.replace("target=8", "target=2"),
                    "fort.follow group=10 battery=10", "fort.wait group=3 battery=3"):
            with self.assertRaises(ValueError):
                check(row)

    def test_repositioning_guns_and_supporting_the_original_assault(self):
        step = "fort.adjust gun=10 tower=5 range=700 reply=600 at=12,9 dist=612 hp=80"
        keep = "fort.continue group=3 at=8,16 goal=18,4"
        def orders(*rows):
            return list(fort.responses([message(80, row) for row in rows], 3, fort.ESCORT))
        self.assertEqual([r["label"] for r in orders(step, keep)], ["fort.adjust", "fort.continue"])
        for row in (keep.replace("=3", "=0"), step.replace("=5 ", "=10 "), step.replace("700", "600"),
                    step.replace("80", "0")):
            with self.assertRaises(ValueError):
                orders(row)

    def test_wing_requires_payment_and_elapsed_pressure(self):
        hit = "fort.wing post=42 at=7,5 hp=700/1000 worker=17 from=1,5 site=13,5 when=1000"
        order = command(181000, "build", 25, first=17)
        good = [message(181000, hit), order]
        self.assertEqual(len(list(fort.responses(good, 3, "fort.wing"))), 1)
        for lines in (good[:1], good+good, [message(181000, hit.replace("700/", "800/")), order],
                      [message(181000, hit.replace("13,5", "10,5")), order],
                      [message(181000, hit.replace("when=1000", "when=999")), order],
                      [good[0], order.replace("result=ok", "result=error")]):
            with self.assertRaises(ValueError):
                list(fort.responses(lines, 3, "fort.wing"))

    def test_loss_requires_real_victim_and_attacker_before_the_clock(self):
        lost = "EE-AI 9 p2 cp building.lost unit=b_wall_bronze id=4 built=1 last_owner=1"
        lines = [lost, lost.replace("built=1", "built=0"), lost.replace("last_owner=1", "last_owner=2"),
                 lost.replace("9 p2", "10 p2"), lost.replace("p2", "p1"),
                 message(8, "fort.face site=2,3", 2), message(11, "fort.face site=4,5", 2)]
        self.assertEqual(fort.fort_losses(lines, 1, 10),
                         dict(broken_walls=1, unfinished_works=1, broken_gates=0, broken_towers=0, enemy_proposals=1))

    def test_in_front_and_off_the_gate_road(self):
        choice = dict(site="5,5", gate="3,1", old="3,0", home="0,0", normal="0,1")
        fort.direction(choice)
        fort.direction(choice | dict(normal="1,1", old="-1,-1"))
        for edit in (dict(site="3,5"), dict(site="1,1"), dict(old="5,3"), dict(normal="0,0"),
                     dict(home="0,1"), dict(site="3,0")):
            with self.assertRaises(ValueError):
                fort.direction(choice | edit)

    def test_actual_range_and_completion(self):
        def observe(*posts):
            return fort.gate_sample(1, (5, 5), ((2, 5), (8, 5)), (5, 0), posts)
        front = dict(at="8,9", range="500", built="1")
        back = front | dict(at="5,1")
        self.assertEqual(observe(front, front)["outer_towers"], 2)
        self.assertEqual(observe(back)["covered"], 1)
        self.assertEqual(observe(back)["outside"], 0)
        self.assertEqual(observe(front | dict(built="0"))["covered"], 0)
        self.assertEqual(observe(front | dict(range="499"))["covered"], 0)

    def test_potential_orders_and_duplicate_surveys(self):
        survey = message(60001, "fort.seen town=3,5 walls=2 gates=1 factories=1 idle=1")
        gun = message(60001, "fort.option type=gun_siege04_catapult can=1 pay=1 obsolete=0 have=0 want=1")
        rows = [survey, gun, survey.replace("60001", "60002"), gun.replace("60001", "60002")]
        totals, _, _, samples = fort.inspect(rows, 3, 70000, {}, {})
        self.assertEqual((len(samples), totals["opportunities"], totals["waiting"]), (2, 1, 1))
        with self.assertRaises(ValueError):
            fort.observation([survey, survey], 3)
        with self.assertRaises(ValueError):
            fort.observation([gun], 3)

    def test_tower_id_exact_after_rebuild(self):
        lines = [message(11, "fort.face site=7,8 gate=4,4"),
                 command(11, "build", 25, first=99, b=1),
                 message(11, "fort.start at=7,8 class=b_guard_tower_a builder=99"),
                 message(12, "fort.post id=1 built=0"),
                 command(13, "repair", 1, first=98),
                 "EE-AI 15 p3 cp unit.death id=99 unit=citizen",
                 "EE-AI 16 p3 cp building.lost unit=b_guard_tower_a id=1 built=0",
                 command(17, "build", 25, first=97, b=2),
                 message(17, "fort.start at=7,8 class=b_guard_tower_a builder=97"),
                 message(18, "fort.post id=2 built=1"),
                 "EE-AI 19 p1 cp unit.death id=13 unit=citizen killer=3:b_guard_tower_a:s last=2",
                 "EE-AI 20 p1 cp unit.death id=14 unit=citizen killer=3:b_guard_tower_a:s last=2"]
        a, b = fort.tower_records(lines, 3, 20)
        self.assertEqual((a["forward"], a["crew_dead_2m"], a["workers"], a["built"]), (1, 1, 2, 0))
        self.assertEqual((a["kills"], b["kills"], b["first_built"], b["forward"]), (0, 1, 18, 0))
        self.assertIsNone(list(fort.tower_records(lines, 3, 18))[1]["built"])

    def test_forward_foundations_and_hits_at_a_common_deadline(self):
        face = message(10, "fort.face gate=4,4 home=4,2 normal=0,1 old=-1,-1 site=6,7")
        towers = {"9": "b_guard_tower_copper"}
        build = command(10, "build", 9, b=25)
        lines = [face, command(10, "build", 9, b=99, seat=2), build + " | f=10 w=3 s=0 g=1 i=4",
                 message(10, "build.start b_guard_tower_copper"), command(11, "repair", 25),
                 "EE-AI 12 p3 combat hit source=25 victim=45 owner=2 hp=8",
                 "EE-AI 13 p2 cp unit.death id=45 unit=citizen killer=3:b_guard_tower_bronze:t last=25",
                 "EE-AI 14 p3 cp building.lost unit=b_guard_tower_bronze id=25 built=1 x=6 y=7"]
        early, = gates.sites(lines, 3, 12, towers)
        self.assertEqual((early["id"], early["stone"], early["start"], early["repairs"]), ("25", 2, 1, 1))
        self.assertIsNone(early["built"])
        final, = gates.sites(lines, 3, 15, towers)
        self.assertEqual((final["built"], final["damage"], final["kills"], final["lost_ms"]), (1, 8, 1, 14))
        late = "EE-AI 15 p3 combat hit source=25 victim=46 owner=2 hp=6"
        follow, = gates.sites(lines+[late], 3, 16, towers)
        self.assertEqual((follow["hits"], follow["damage"]), (2, 14))
        worker = "EE-AI 15 p2 next next.death unit=citizen x=6 y=7 id=46 killer=3:b_guard_tower_bronze:t"
        credited, = gates.sites(lines+[late, worker], 3, 17, towers)
        self.assertEqual((credited["kills"], credited["citizens"]), (2, 2))
        for wrong in (worker.replace("15 p2", "16 p2"), worker.replace("id=46", "id=47"),
                      worker.replace("15 p2", "15 p1"), worker.replace("6 y=7", "-10000 y=-10000")):
            unmatched, = gates.sites(lines+[late, wrong], 3, 17, towers)
            self.assertEqual(unmatched["kills"], 1)
        with self.assertRaises(ValueError):
            gates.sites(lines[:-1] + [lines[-1].replace("built=1", "built=0")], 3, 15, towers)

    def test_forward_proposal_does_not_claim_later_builds(self):
        face = message(10, "fort.face gate=4,4 home=4,2 normal=0,1 old=-1,-1 site=6,7")
        towers = {"9": "b_guard_tower_copper"}
        build = command(11, "build", 9, b=25)
        rejected = command(10, "build", 9, b=25, result="blocked")
        different = [face, command(10, "move", 7), command(10, "build", 9, b=25)]
        for lines, result in (([face, build], "no order"), ([face, rejected, build], "blocked"),
                              (different, "no order")):
            row, = gates.sites(lines, 3, 12, towers)
            self.assertEqual(row["result"], result)
            self.assertIsNone(row["id"])
            self.assertIsNone(row["built"])
        with self.assertRaises(ValueError):
            gates.sites([face, command(10, "build", 17)], 3, 12, towers)

    def test_repair_receipt_and_cooldown(self):
        data = "fort.mend post=20 at=12,6 hp=790/1000 worker=3 from=0,6 job=gather"
        a, b = message(5, data), message(45005, data)
        self.assertEqual(len(list(fort.responses([a, b], 3, "fort.mend"))), 2)
        for lines in ([a, a], [a.replace("790", "900")], [a.replace("12,6", "13,6")]):
            with self.assertRaises(ValueError):
                list(fort.responses(lines, 3, "fort.mend"))
        with self.assertRaises(ValueError):
            list(fort.tower_records([a], 3, 100))


class Guns(unittest.TestCase):
    def test_purchase_is_the_first_changed_command(self):
        order = dict(label="fort.battery", ms=1500, army="32", tech="4028", factory="55")
        row = dict(policy="livegun", order_ms=1500, tick_ms=1501, opponent_ms=None,
                   changed="train n=1 a=4028 b=1 first=55 result=ok")
        fort.check_purchase(row, [order])
        fort.check_purchase(dict(row, order_ms=None), [])
        for game, purchases in ((row, []), (row, [dict(order, army="31")]), (row, [dict(order, factory="56")]),
                                (dict(row, policy="home"), [order]), (dict(row, tick_ms=1200), [order]),
                                (dict(row, opponent_ms=1300), [order]), (dict(row, order_ms=1499), [order])):
            with self.assertRaises(ValueError):
                fort.check_purchase(game, purchases)

    def test_spacing_is_disjoint_and_preserves_the_outer_escort(self):
        line = ("fort.line id=10 group=7 task=raid guards=1/2/5 members=7 towers=0 walls=2 road=1"
                " far=0 armed=2 nearest=90")
        full = line.replace("1/2/5", "1/4/5")
        sample, = guns.spacing([message(1, line), message(2, full), message(3, full.replace("road=1", "road=0")),
                                message(4, full.replace("armed=2", "armed=0"))], 3)
        self.assertEqual((sample["samples"], sample["near"], sample["away"], sample["separated"],
                          sample["within_12"], sample["mobile"], sample["distant"], sample["clear"]),
                         (4, 4, 1, 1, 1, 1, 1, 1))
        with self.assertRaises(ValueError):
            list(guns.spacing([message(1, line.replace("1/2/5", "1/6/5"))], 3))

    def test_ram_never_counts_as_gun_or_pending_gun(self):
        ram = dict(type="siege04_ram", can=1, pay=1, obsolete=0, want=22, have=1)
        cat = dict(ram, type="gun_siege04_catapult", want=0, have=0)
        self.assertEqual(fort.battery_options([ram, cat]), (True, False, False))
        self.assertEqual(fort.battery_options([ram, dict(cat, want=1, pay=0)]), (False, False, False))
        self.assertEqual(fort.battery_options([dict(cat, want=1), ram]), (True, False, True))

    def test_single_budget_charge(self):
        d = dict(stock="3476/135/125/579/1299", goal="3168/0/0/1650/1650", rates="545/240/105/192/113",
                 cost="0/120/0/120/0", req="1", pending="4", share="1000", tech="4028")
        payment = dict(f="3476", w="15", s="125", g="459", i="1299", result="ok", first="17", a="4028",
                       b="1", n="1")
        spent = set()
        fort.receipt(d, payment, spent)
        covered = d | dict(tower="303", wall="304", at="19,31", face="28,31")
        fort.receipt(covered, payment, set())
        for edit in (dict(tower="304"), dict(face="28,32"), dict(tower="0")):
            with self.assertRaisesRegex(ValueError, "covering"):
                fort.receipt(covered | edit, payment, set())
        spare = d | dict(spare="1", army="32")
        for edit in ({}, dict(army="31", goal="3168/0/0/800/1650")):
            with self.assertRaises(ValueError):
                fort.receipt(spare | edit, payment, set())
        fort.receipt(spare | dict(goal="3168/0/0/800/1650"), payment, set())
        self.assertEqual(spent, {4})
        with self.assertRaises(ValueError):
            fort.receipt(d, payment, spent)
        for edit in (dict(cost="0/120/0/100/0"), dict(pending="0"), dict(rates="545/240/105/100/113"),
                     dict(goal="3168/0/0/800/1300")):
            with self.assertRaises(ValueError):
                fort.receipt(d | edit, payment, set())
        with self.assertRaises(ValueError):
            fort.receipt(d, payment | dict(result="error"), set())

    def test_distinguish_direct_gate_hits_from_nearby_damage(self):
        fire = "fort.fire gun=91 target=7 site=3,5 type=b_gate_bronze at=3,1 escorts=6 range=700 task=attack"
        hit = "EE-AI 11 p3 combat hit source=91 victim=7 owner=2 hp=350 x=3 y=5"
        lines = [message(10, fire), command(10, "attack", 7, first=91), hit, hit.replace("victim=7", "victim=8"),
                 hit.replace("victim=7", "victim=9").replace("x=3", "x=7"),
                 hit.replace("source=91", "source=92"), hit.replace("11 p3", "12 p3")]
        episode, = guns.targets(lines, 3, 12)
        self.assertEqual((episode["hits"], episode["damage"], episode["nearby_damage"]), (1, 350, 350))
        with self.assertRaises(ValueError):
            guns.targets([lines[0], *lines[2:]], 3, 12)

    def test_escort_damage_requires_correct_source_target_and_time(self):
        call = ("fort.volley group=1 task=attack target=7 type=b_wall_bronze at=3,5 guns=1 escorts=4"
                " range=700 reply=0 gun=91 origin=3,1 goal=3,12")
        hit = "EE-AI 11 p1 combat hit source=91 victim=7 owner=2 hp=350 x=3 y=5"
        lines = [message(10, call, 1), hit, hit.replace("victim=7", "victim=8"),
                 hit.replace("source=91", "source=94"), hit.replace("11 p1", "9 p1"),
                 "EE-AI 12 p2 cp building.lost unit=b_wall_bronze id=7 last=91 last_owner=1",
                 message(13, "fort.passage group=1 task=attack target=7 at=3,5", 1)]
        row, = guns.batteries(lines, 1, 14)
        self.assertEqual((row["damage"], row["destroyed_by_gun"], row["passage_ms"]), (350, 1, 13))
        sim = [message(10, call, 1), hit, lines[5]+" built=1", message(12, call.replace("target=7", "target=8"), 1),
               hit.replace("11 p1", "12 p1"), hit.replace("11 p1", "12 p1").replace("victim=7", "victim=8")]
        first, second = guns.batteries(sim, 1, 14)
        self.assertEqual((first["destroyed"], first["built"], first["stop"]), (12, "1", 12))
        self.assertEqual((first["damage"], second["damage"]), (350, 350))
        for edit in ("at=9,5", "at=3,0", "reply=650", "escorts=2"):
            change = {"at": "at=3,5", "reply": "reply=0", "escorts": "escorts=4"}[edit.split("=")[0]]
            with self.assertRaises(ValueError):
                guns.batteries([message(10, call.replace(change, edit), 1)], 1, 14)
        with self.assertRaises(ValueError):
            guns.batteries(lines[1:], 1, 14)

    def test_aims_hits_and_last_hits(self):
        gun = "fort.gun id=17 at=4,1 type=gun_siege04_catapult range=800 action=attack kind=b_gate_a task=raid size=11"
        lines = [message(5, gun), message(6, gun.replace("raid", "push")),
                 "EE-AI 7 p3 combat hit source=17 victim=2 owner=2 hp=25",
                 "EE-AI 8 p2 cp building.lost unit=b_gate_a id=2 last=17 last_owner=3 built=1",
                 "EE-AI 9 p2 cp building.lost unit=b_town_center id=3 last=17 last_owner=3 built=0",
                 "EE-AI 10 p2 cp unit.death unit=inf id=4 killer=3:cannon:s last=17",
                 "EE-AI 11 p3 cp unit.death unit=gun_siege04_catapult id=17 killer=2:archer:s last=29"]
        unit, = guns.follow(lines, 3, 15)
        self.assertEqual((unit["raid"], unit["push"], unit["wall_aim"], unit["hits"]), (1, 1, 2, 1))
        self.assertEqual((unit["wall_kills"], unit["foundations"], unit["troop_kills"], unit["lost_ms"]),
                         (1, 1, 1, 11))
        with self.assertRaises(ValueError):
            list(guns.follow([*lines, message(12, gun)], 3, 15))


if __name__ == "__main__":
    unittest.main()
