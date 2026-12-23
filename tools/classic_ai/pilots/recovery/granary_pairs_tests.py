"""Run the queue trace checks with python3 -I from the checkout."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import granary_pairs as gp


def build(ms, verb="queue", seat=2):
    return f"EE-AI {ms} p{seat} next next.print classic_lua build.{verb} b_granary | f=15"


class Granaries(unittest.TestCase):
    def test_garrison_differences_require_a_matching_command(self):
        first = "EE-AI 10 p2 next next.cmd garrison n=1 a=22 b=0 ids=fe5 first=5 result=ok reason=none | f=18"
        grant = "EE-AI 10 p2 next next.garrison_fill id=22 n=4 done=0 | f=18"
        self.assertIsNone(gp.check_garrisons([first, first, grant], [first], 2))
        redirect = first.replace("a=22", "a=99")
        self.assertIsNone(gp.check_garrisons([first, redirect, grant.replace("=22", "=99")], [first], 2))
        self.assertIsNone(gp.check_garrisons([first, grant], [first, grant], 2))
        for extra in (grant.replace("done=0", "done=1"), grant.replace("=22", "=23"),
                      grant.replace("10 p2", "11 p2"), first.replace("f=18", "f=17"),
                      first.replace("first=5", "first=6"), first.replace("p2", "p1"), build(11)):
            with self.assertRaises(ValueError):
                gp.check_garrisons([first, extra], [first], 2)
        for old, new in (([grant], []), ([first], []), ([first], [first, first])):
            with self.assertRaises(ValueError):
                gp.check_garrisons(old, new, 2)

    def test_garrison_batch_checks_members(self):
        members = "EE-AI 10 p2 next next.members garrison ids=fe5 units=5,6 | f=18"
        cmd = "EE-AI 10 p2 next next.cmd garrison n=2 a=22 b=0 ids=fe5 first=5 result=ok reason=none | f=18"
        self.assertIsNone(gp.check_garrisons([members, cmd] * 2, [members, cmd], 2))
        for extra in ([cmd], [members], [members.replace("5,6", "5,7"), cmd]):
            with self.assertRaises(ValueError):
                gp.check_garrisons([members, cmd, *extra], [members, cmd], 2)

    def test_games_before_the_first_granary(self):
        with TemporaryDirectory() as tmp:
            p, s = Path(tmp) / "positions", Path(tmp) / "sites"
            early = [(dict(seed=1, seat=2, policy=tag), []) for tag in ("control", "early")]
            for path, results in ((s, early), (None, early * 2), (None, [])):
                with self.assertRaises(ValueError):
                    gp.output(p, path, results)
            self.assertFalse(p.exists() or s.exists())
            gp.output(p, None, early)
            self.assertEqual(p.read_text(), "seed,seat,policy\n1,2,control\n1,2,early\n")
            early[0][1].append(dict(ms=100))
            with self.assertRaises(ValueError):
                gp.output(p, p, early)
            gp.output(p, s, early)
            self.assertEqual(s.read_text(), "ms\n100\n")

    def test_only_food_can_yield_the_warning_slot(self):
        food = ("EE-AI 100 p2 next next.print classic_lua tower.skip kind=food site=1 "
                "from=42,47 to=47,67 tower=52,69 | f=3")
        gold = food.replace("food", "gold").replace("42,47", "35,58")
        order = "EE-AI 100 p2 next next.cmd gather n=1 a=123"
        self.assertEqual(gp.check_forage([food, order], [order, gold], 2), 1)
        self.assertEqual(gp.check_forage([food], [], 2), 1)
        self.assertEqual(gp.check_forage([gold], [gold], 2), 0)
        for other in ([gold, gold, order], [gold], [order, gold.replace("100 ", "110 ")],
                      [order, gold.replace("p2 ", "p1 ")], [order, gold.replace("f=3", "f=7")],
                      [order, food.replace("site=1", "site=0")], [order.replace("123", "135")]):
            with self.assertRaises(ValueError):
                gp.check_forage([food, order], other, 2)
        with self.assertRaises(ValueError):
            gp.check_forage([gold], [], 2)

    def test_handoff_requires_own_off_map_removal_and_matches_later_deadlines(self):
        death = ("EE-AI 80 p2 next next.death unit=citizen x=-10000 y=-10000 d=14196 "
                 "epoch=2 killer=1:archer:s doing=other id=24 | f=75")

        def loss(ms, worker, until=0):
            return (f"EE-AI {ms} p2 - next.print classic_lua cutters.loss worker={worker} "
                    f"tree=8 order=10 until_ms={until} | f=75")

        order = "EE-AI 120 p2 next next.cmd garrison n=1 | f=75"
        before = [death, loss(100, 24), order, loss(200, 25, 120200), loss(90200, 26, 210200)]
        after = [death, order, loss(200, 25), loss(90200, 26, 210200)]
        self.assertEqual(list(gp.handoff_reports(before, 2)), after)
        self.assertEqual(list(gp.handoff_reports(before, 1)), before)
        for line in (death.replace("p2", "p1"), death.replace("x=-10000", "x=1"), death.replace("24", "42")):
            self.assertEqual(list(gp.handoff_reports([line, loss(100, 24)], 2)), [line, loss(100, 24)])
        with self.assertRaises(ValueError):
            gp.skipped_orders(gp.handoff_reports(before, 2), after[:-1] + [loss(90200, 26)])

    def test_handoff_deadline_survives_a_single_loss_until_cleanup(self):
        lines = [f"EE-AI {ms} p2 next next.print classic_lua cutters.loss worker={i} "
                 f"tree=3 order=0 until_ms={deadline}"
                 for i, (ms, deadline) in enumerate(((1, 0), (2, 120002), (120002, 120002), (240003, 0)))]
        self.assertEqual(list(gp.handoff_reports(lines, 2)), lines)

    def test_cutter_audit_keeps_orders_and_other_seats(self):
        loss = "EE-AI 100 p2 - next.print classic_lua cutters.loss worker=24 tree=8 order=10 until_ms=0 | f=75"
        offer = "EE-AI 200 p2 next next.print classic_lua cutters.offer worker=53 tree=8 dest=1 start=1,2 site=2,8"
        others = [loss.replace("p2 ", "p1 "), offer.replace("p2 ", "p1 "), loss.replace("next.print", "next.cmd"),
                  offer + " extra=2", offer.replace("dest=1", "missing=1")]
        self.assertEqual(list(gp.without_cutter_reports([loss, offer] + others, 2)), others)

    def test_assembly_audit_keeps_commands_and_the_other_seat(self):
        line = "EE-AI 100 p1 next next.print classic_lua sea.assemble id=31 held=2 boats=5 place=22,35 d=66 | f=3"
        others = [line.replace("p1 ", "p2 "), line.replace("boats=5", "boats=1"), line.replace("held=2", "held=0"),
                  line.replace("next.print", "next.cmd"), line.replace("d=66", "d=66 unknown=2")]
        self.assertEqual(list(gp.without_assembly_reports([line] + others, 1)), others)

    def test_identical_ticks_allow_only_retired_slots_and_released_costs(self):
        header = "EE-AI 100 p2 next next.print "
        close = header + "classic_lua army.retire id=8 held=0 drop=5 slots=0 | f=30"
        gone = header + "group gone id=8 task=defend lost=0 | f=30"
        army = header + "classic_lua army groups=3 units=44 slots=12 packages=1 allowance=14 room=15 | f=30"
        summary = header + "classic_lua t=1 cit=21/39 need=50/100/0/-50/0 adv=false | f=30"
        new = army.replace("groups=3", "groups=2").replace("slots=12", "slots=7").replace("allowance=14", "allowance=19")
        released = summary.replace("/100/0/-50/", "/-25/0/-75/")
        command = "EE-AI 110 p2 next next.cmd train n=1 a=1074 first=99 result=ok"
        before = [army, summary, command, gone.replace("100", "120")]
        after = [close, gone, new, released, command]
        gp.check_retirements(before, after, 2)
        gp.check_retirements([summary, command], [released, command], 2)
        with self.assertRaises(ValueError):
            gp.check_retirements(before, after, 1)
        for key, value in [("id=8", "id=5"), ("drop=5", "drop=4"), ("held=0", "held=3"),
                           ("lost=0", "lost=2"), ("units=44", "units=43"), ("allowance=19", "allowance=13"),
                           ("f=30", "f=29"), ("/-25/", "/125/"), ("cit=21", "cit=23"), ("first=99", "first=100")]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                gp.check_retirements(before, [line.replace(key, value) for line in after], 2)
        with self.assertRaises(ValueError):
            gp.check_retirements(before, after[:-1], 2)

    def test_identical_ticks_allow_only_unpaid_refill_records(self):
        prefix = "EE-AI 10 p2 next next.print classic_lua "
        trim = prefix + "labor.trim pending=5 paid=0 cut=2 | f=30"
        add = prefix + "labor.reopen pending=3 paid=0 add=1 | f=30"
        jobs = prefix + "labor.jobs fields=12 land_target=39"
        summary = prefix + "t=1 cit=23/39 need=-10/20/30/40/50 adv=true | f=30"
        extra = summary.replace("-10/", "40/")
        order = "EE-AI 10 p2 next next.cmd train n=1 a=1074 first=99 result=ok"
        base = [trim, order, jobs, summary]
        changed = [trim, add, jobs, order, extra]
        gp.check_refills(base, changed, 2)
        with self.assertRaises(ValueError):
            gp.check_refills(base, [trim, jobs, order, extra], 2)
        with self.assertRaises(ValueError):
            gp.check_refills(base, [trim.replace("cut=2", "cut=5"), add, order, jobs, extra], 2)
        for wrong in (changed[1:], changed[:-1], changed + [order], [trim, add, extra],
                      changed[:-1] + [extra.replace("40/20", "41/20")],
                      changed[:-1] + [extra.replace("40/20", "40/21")],
                      changed[:-1] + [extra.replace("40/20", "540/20")],
                      [line.replace("fields=12", "fields=11") for line in changed],
                      [line.replace("first=99", "first=98") for line in changed],
                      [line.replace("pending=3", "pending=0") for line in changed],
                      [line.replace("add=1", "add=3") for line in changed]):
            with self.assertRaises(ValueError):
                gp.check_refills(base, wrong, 2)
        with self.assertRaises(ValueError):
            gp.check_refills(base, changed, 1)

    def test_only_accept_complete_extra_skip_with_strict_event_order(self):
        queued = build(10).replace(" |", " e=2 |")
        second = queued.replace("build.queue b_granary e=2", "granary.second id=9 age=181000")
        skip = second.replace("second id=9 age=181000", "skip id=9 reason=no_home_site")
        done = build(15, "start")
        other = build(11, seat=1)
        events = [queued, second, other, skip, done]
        self.assertEqual(gp.skipped_orders([other], [other]), 0)
        self.assertEqual(gp.skipped_orders([other], events, 2), 1)
        for seat, changed in ((None, events), (1, events), (2, events[:-1]), (2, events[1:]),
                              (2, [queued, second, other, skip.replace("id=9", "id=10"), done]),
                              (2, [queued, second, skip, done]), (2, [other, *events]),
                              (2, [queued, second, other, "EE-AI 15 p2 next next.cmd build", skip, done])):
            with self.assertRaises(ValueError):
                gp.skipped_orders([other], changed, seat)

    def test_blocked_plot_rechecks_and_cooldown(self):
        queue = build(10).replace(" |", " e=2 |")
        block = build(10).replace("build.queue b_granary", "granary.blocked id=7 fields=5")
        skip = build(15).replace("build.queue b_granary", "granary.skip id=7 reason=reopened")
        done = build(15, "start")
        demand = build(60009).replace("build.queue b_granary", "demand of=80 granary=unfinished")
        cool = demand.replace("unfinished", "cooldown")
        extra = [queue, block, skip, done]
        for why in ("reopened", "no_home_site"):
            events = [queue, block, skip.replace("reopened", why), done, cool]
            self.assertEqual(gp.skipped_orders([demand], events, 2, blocked=True), 1)
            with self.assertRaises(ValueError):
                gp.skipped_orders([demand], events, 2)
        for before, after in (
            (demand, [cool]), (demand, [*extra, cool.replace("of=80", "of=81")]),
            (demand, [*extra, cool.replace("f=15", "f=20")]),
            (demand.replace("60009", "60010"), [*extra, cool.replace("60009", "60010")]),
            (demand, [queue, block.replace("fields=5", "fields=12"), skip, done, cool]),
            (demand, [queue, block, skip.replace("id=7", "id=8"), done, cool]),
            (demand, [queue, block, skip, build(16, "start"), cool]),
        ):
            with self.assertRaises(ValueError):
                gp.skipped_orders([before], after, 2, blocked=True)

    def test_module_list_requires_every_change_and_excludes_unrelated_edits(self):
        old = {"civ.lua": "old", "build.lua": "same"}
        new = {"civ.lua": "new", "build.lua": "same"}
        gp.check_modules(old, new, ["civ.lua"])
        for expected in (["build.lua"], ["build.lua", "civ.lua"]):
            with self.assertRaisesRegex(ValueError, "expected changes"):
                gp.check_modules(old, new, expected)
        with self.assertRaisesRegex(ValueError, "expected changes"):
            gp.check_modules(old, dict(new, extra="added"), ["civ.lua"])

    def test_at_cutoff(self):
        lines = [build(10, seat=1), build(12), build(15, "start"), build(18), build(30, "start")]
        self.assertEqual(list(gp.orders(lines, 2, 25)), [(12, 15), (18, None)])

    def test_overlap(self):
        with self.assertRaisesRegex(ValueError, "overlapping"):
            list(gp.orders([build(10), build(12)], 2, 25))

    def test_stall_requeues_a_replacement_in_front(self):
        lines = [build(10), build(12, "stalled"), build(12, "start"), build(15, "start")]
        self.assertEqual(list(gp.orders(lines, 2, 25)), [(12, 12), (10, 15)])

    def test_missing_request(self):
        with self.assertRaisesRegex(ValueError, "missing"):
            list(gp.orders([build(12, "start")], 2, 25))

    def test_only_credit_the_verified_store(self):
        lines = [build(10), build(10, "start"), build(12),
                 "EE-AI 15 p2 next next.print classic_lua granary.site x=61 y=26 plots=4",
                 "EE-AI 15 p2 next next.cmd build n=1 a=52 b=33 result=ok",
                 build(15, "start"), "EE-GAME 16 p2 granary x=61 y=26 planted=4",
                 "EE-AI 18 p2 - deposit unit=22 res=2 amount=15 store=33",
                 "EE-AI 19 p2 - deposit unit=22 res=2 amount=15 store=34",
                 build(20), "EE-AI 30 p2 - deposit unit=23 res=2 amount=15 store=33"]
        with TemporaryDirectory() as tmp:
            log = Path(tmp) / "game.log"
            log.write_text("\n".join(lines) + "\n")
            dropped, started, pending = gp.sites(log, 2, 25)
        self.assertIsNone(dropped["store"])
        self.assertEqual(dropped["observed_wait_ms"], 0)
        self.assertEqual((started["store"], started["planted"], started["food"]), (33, 4, 15))
        self.assertEqual((started["observed_wait_ms"], started["first_ms"]), (3, 18))
        self.assertIsNone(started["food_5m"])
        self.assertIsNone(pending["dequeued_ms"])
        self.assertEqual(pending["observed_wait_ms"], 5)


if __name__ == "__main__":
    unittest.main()
