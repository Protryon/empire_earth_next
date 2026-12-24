"""Check the decision, command and time boundaries used in the response pilots."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_after as after
import copper_dispatch as dispatch
import copper_frontier as frontier
import copper_hiring as hiring
import copper_scouts as scouts


def line(msg, ms=100, seat=1, *, cmd=False):
    kind = "next.cmd" if cmd else "next.print classic_lua"
    return f"EE-AI {ms} p{seat} next {kind} {msg} | f=0 w=0 s=0 g=0 i=0"


def train(tech, ms=100, result="ok", seat=1):
    return line(f"train n=1 a={tech} b=1 first=14 result={result} reason=none", ms, seat, cmd=True)


def events(arm, *items):
    return list(frontier.decisions(items, 1, arm, {"2024": "inf02_spearman"}))


def sample(ms, n):
    return dict(ms=ms, army=n, workers=2, working=1, gather_gold=0, gather_iron=1)


class Frontier(unittest.TestCase):
    def test_charge_only_resources_that_refill_early(self):
        data = dict(rates="200/10/0/80/20", stock="300/30/0/100/120",
                    goal="600/0/0/200/180", delay=3000)
        old = [10, 0, 0, 0, 0]
        frontier.refill(data, old, [110, 0, 0, 0, 0])
        no_iron = data | dict(rates="200/10/0/80/0", delay=5000)
        frontier.refill(no_iron, old, [110, 0, 0, 0, 0])
        for changed in ([111, 0, 0, 0, 0], [110, 0, 0, 0, 1], [10, 1, 0, 0, 0]):
            with self.assertRaises(ValueError):
                frontier.refill(data, old, changed)
        with self.assertRaises(ValueError):
            frontier.refill(no_iron, old, [110, 0, 0, 0, 1])
        with self.assertRaises(ValueError):
            frontier.refill(data | dict(delay=5000), old, [110, 0, 0, 0, 0])

    def test_repeated_orders_share_one_allowance_for_the_slowest_resource(self):
        d = dict(rates="200/10/0/80/20", stock="300/30/0/100/120",
                 goal="600/0/0/200/180", delay=3000, late="0/0/0/0/20")
        old = [0]*5
        paid = [100, 0, 0, 0, 20]
        late = frontier.refill(d, old, paid, old)
        self.assertEqual(late, [0, 0, 0, 0, 20])
        with self.assertRaises(ValueError):
            frontier.refill(d | dict(late="0/0/0/0/21"), paid, [100, 0, 0, 0, 21], late)
        with self.assertRaises(ValueError):
            frontier.refill(d | dict(late="0/0/0/0/0"), old, paid, old)
        # When the iron rate falls, a food-only purchase can still be legal.
        d.update(rates="200/10/0/80/0", delay=5000)
        self.assertEqual(frontier.refill(d, paid, [200, 0, 0, 0, 20], late), late)

    def test_only_the_survey_for_this_strategy_can_be_used(self):
        self.assertEqual(scouts.survey_arm("homescan"), "homemap")
        self.assertEqual(scouts.survey_arm("draft"), "trail")
        with self.assertRaises(ValueError):
            scouts.survey_arm("homemap")

    def test_labor_accounts_for_both_ends_of_each_step(self):
        values = [dict(sample(0, 4), idle=1, boats=2),
                  dict(sample(30_000, 4), idle=3, boats=2)]
        self.assertEqual(hiring.labor(values)["idle_minutes"], 1)
        for t in [0, 60_000]:
            with self.assertRaises(ValueError):
                hiring.labor([values[0], dict(values[-1], ms=t)])

    def test_one_unfinished_post_only_on_the_expected_seat(self):
        record = "aid.empty town=16778709 x=98 y=54"
        self.assertEqual(events("postgoal", line(record))[0]["town"], "16778709")
        with self.assertRaises(ValueError):
            events("postgoal", line(record, seat=2))
        with self.assertRaises(ValueError):
            events("postgoal", line(record.replace("x=98", "x=-1")))

    def test_case_switch_rejects_a_change_to_the_opening(self):
        msg = "aid.site town=4 sites=1 others=3"
        with self.assertRaises(ValueError):
            events("sitecase", line(msg))
        self.assertEqual(len(events("sitecase", line(msg, 6049754))), 1)

    def test_no_order_change_permits_only_a_smaller_empty_package_count(self):
        report = "army groups=4 units=0 slots=99 packages=2 allowance=0 room=189"
        before = line(report)
        after_report = line(report.replace("packages=2", "packages=1"))
        decision = line("aid.empty town=6 x=40 y=52")
        compare = frontier.package_changes
        self.assertEqual(compare([before], [decision, after_report], 1, 100), 1)
        for changed in (after_report.replace("units=0", "units=1"), after_report.replace("p1", "p2"),
                        after_report.replace("slots=99", "slots=98"), after_report.replace("packages=1", "packages=3")):
            with self.assertRaises(ValueError):
                compare([before], [changed], 1, 100)
        with self.assertRaises(ValueError):
            compare([before], [after_report], 1, 101)
        with self.assertRaises(ValueError):
            compare([before], [], 1, 100)

    def test_repair_only_after_successful_command_for_same_site_this_step(self):
        hold = line("repair.held worker=21 site=32")
        build = "build n=1 a=43 b=32 first=21 result=ok reason=none"
        self.assertEqual(len(events("foreman", line(build, cmd=True), hold)), 1)
        for receipt in (line(build, 99, cmd=True), line(build.replace("ok", "failed"), cmd=True),
                        line(build.replace("32", "31"), cmd=True), line(build, seat=2, cmd=True)):
            with self.assertRaises(ValueError):
                events("foreman", receipt, hold)

    def test_adjusted_temple_spending_cannot_hide_a_fighter(self):
        msg = "reserve.defer missing=gold class=priest n=4 to=3"
        self.assertEqual(events("faithpay", line(msg))[0]["class"], "priest")
        with self.assertRaises(ValueError):
            events("faithpay", line(msg.replace("priest", "inf02_spearman")))
        with self.assertRaises(ValueError):
            events("drypay", line(msg.replace("gold", "food")))

    def test_extra_orders_exhaust_both_a_receipt_and_an_allowance(self):
        start = line("guard.budget to=3 start=20 ready=9 limit=90/0/0/0/60")
        msg = "guard.soldier to=3 class=inf02_spearman tech=2024 start=20 ready=9 left=60/0/0/0/30"
        paid = line(msg)
        self.assertEqual(len(events("oneguard", start, train(2024), paid)), 2)
        for seq in ([start, paid], [start, train(2024, 99), paid], [start, train(2024, result="bad"), paid],
                    [start, start], [start, train(2024), paid, line(msg.replace("60/", "30/"))],
                    [start, train(2024), line(msg.replace("60/", "91/"))],
                    [start, train(2024), line(msg.replace("ready=9", "ready=10"))]):
            with self.assertRaises(ValueError):
                events("oneguard", *seq)

    def test_receipts_against_cumulative_deposits(self):
        msg = ("guard.rearm to=4 since=40 class=inf02_spearman tech=2024 start=30 ready=9 "
               "credit=50/0/0/0/50 paid=30/0/0/0/30")
        first = [train(2024), line(msg)]
        self.assertEqual(len(events("rearm", *first)), 1)
        for extra in [msg, msg.replace("paid=30", "paid=51"), msg.replace("paid=30", "paid=10")]:
            with self.assertRaises(ValueError):
                events("rearm", *first, train(2024, 101), line(extra, 101))
        for early in [msg.replace("to=4", "to=3"), msg.replace("since=40", "since=110")]:
            with self.assertRaises(ValueError):
                events("rearm", train(2024), line(early))

    def test_no_credit_to_failed_commands_or_endpoint(self):
        orders = [train(5), train(6), train(7), train(8), train(9), train(9, 130),
                  train(9, 99), train(9, 110, "bad"), train(9, 110, seat=2),
                  line("research n=1 a=3 b=0 result=ok", 115, cmd=True),
                  line("research n=1 a=145 b=0 result=ok", 116, cmd=True)]
        names = dict(zip("56789", ("citizen", "priest", "prophet", "fishing_boat", "inf02_spearman")))
        self.assertEqual(after.amounts(orders, 1, 100, 130, names),
                         dict(trained_citizens=1, trained_temple=2, trained_fishing=1,
                              trained_other=1, ages_paid=1))

    def test_integrate_only_inside_observed_period(self):
        rows = [sample(1, 20), sample(30_000, 4), sample(60_000, 8), sample(90_000, 24)]
        view = after.position(rows, 20_000, 90_000)
        self.assertEqual((view["last_army"], view["army_minutes"], view["covered_ms"]), (8, 3, 30_000))
        self.assertIsNone(after.position(rows, 2, 3)["last_army"])
        with self.assertRaises(ValueError):
            after.position(rows[::-1], 20_000, 90_000)

    def test_after_requires_a_matching_control_even_without_orders(self):
        row = dict(seed="5", seat="1", offset="0", policy="home", sample_ms="500")
        for rows in ([row], [row, row], [row, dict(row, policy="foreman", sample_ms="600")]):
            with self.assertRaises(ValueError):
                list(after.collect(None, rows, [2], "home", "foreman"))

    def test_dispatch_requires_consistent_group_sizes(self):
        msg = "raid.line defender=3 target=5 want=16 free=16 pool=18"
        read = lambda s: list(dispatch.choices([line(s)], 1, "holdline"))[0]
        self.assertEqual(read(msg)["sent"], 16)
        self.assertEqual(read(msg.replace("free=16", "free=15"))["sent"], 0)
        for altered in ("pool=14", "pool=17"):
            with self.assertRaises(ValueError):
                read(msg.replace("pool=18", altered))

    def test_contact_and_mixed_siege_party(self):
        touch = line("raid.contact want=15 pool=17 x=7 y=31 target=10")
        self.assertEqual(next(dispatch.choices([touch], 1, "townclash"))["sent"], 0)
        wait = "siege.wait id=40 class=siege04_ram x=30 y=55 action=move target=-1 group=3 count=4 cx=31 cy=55 goal=42,87 fighters=3"
        self.assertEqual(next(dispatch.choices([line(wait)], 1, "stopmarch"))["members"], 4)
        with self.assertRaises(ValueError):
            next(dispatch.choices([line(wait.replace("fighters=3", "fighters=4"))], 1, "stopmarch"))


if __name__ == "__main__":
    unittest.main()
