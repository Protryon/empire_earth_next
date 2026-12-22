"""Exercise the settlement receipt and retry diagnostics."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import settlement_orders as audit


def events(*lines):
    return (f"EE-AI {s} | f=10 w=45 s=20 g=50 i=65\n" for s in lines)


def loss(ms, n, owner=-1):
    return f"{ms} p1 cp building.lost unit=b_settlement id={n} x=2 y=5 built=0 hp=1 last_owner={owner}"


def build(ms, n):
    return f"{ms} p1 next next.cmd build n=1 a=43 b={n} first=2 result=ok"


class Settlement(unittest.TestCase):
    def test_confirm_delete_and_distinguish_an_attack_at_same_site(self):
        data = audit.measure(events(
            build(1, 8), loss(100, 8), "100 p1 next next.cmd delete n=1 first=8 result=ok",
            build(120, 9), loss(130, 9, 2), build(200, 10), loss(1200, 10),
            "1201 p1 next next.cmd delete n=1 first=10 result=ok", loss(1202, 11)), 1, 1201)
        self.assertEqual((data["starts"], data["enemy"], data["other"]), (3, 1, 2))
        self.assertEqual((data["one_hp"], data["under_second"], data["deleted"]), (2, 1, 1))
        self.assertEqual((data["repeats"], data["worst_tile"], data["worst_count"]), (1, "2,5", 2))

    def test_count_deliveries_only_after_the_accepted_start(self):
        data = audit.measure(events(
            "1 p1 - deposit res=5 amount=14 store=8", build(3, 8), build(4, 9).replace("ok", "refused"),
            "5 p1 - deposit res=5 amount=16 store=8", "6 p1 - deposit res=6 amount=15 store=8",
            "7 p1 - deposit res=5 amount=14 store=9", "8 p2 - deposit res=5 amount=99 store=8"), 1, 12)
        self.assertEqual((data["gold_delivered"], data["new_stores"], data["new_gold"]), (44, 1, 16))

    def test_unmatched_foundation_across_save(self):
        data = audit.measure(events(loss(500, 9)), 1, 500)
        self.assertEqual((data["other"], data["matched"], data["under_second"]), (1, 0, 0))

    def test_changed_only_the_retried_tile_at_the_same_mine(self):
        a = {"id": "20", "from": "2,5", "site": "3,5", "failed": "1"}
        b = dict(a, site="2,6", failed="0")
        self.assertEqual(audit.changed([(4, a)], [(4, b)])["new"], "2,6")
        for bad in [dict(b, id="9"), dict(b, site="3,5"), dict(b, failed="1")]:
            with self.assertRaises(ValueError):
                audit.changed([(4, a)], [(4, bad)])

    def test_ignore_only_the_observed_seats_search_on_identical_ticks(self):
        line = "1 p1 next next.print classic_lua storage.gold site=3,4"
        command = "1 p1 next next.cmd build n=1 a=43 b=6 result=ok"
        audit.check_trace(events(line, command), events(command), 1)
        for other in [command, line.replace("p1", "p2"), line.replace("storage.gold", "build.queue")]:
            with self.assertRaises(ValueError):
                audit.check_trace(events(line, other, command), events(command), 1)

    def test_site_search_is_not_a_receipt(self):
        line = "p1 next next.print classic_lua storage.gold id=1 from=5,6 class=b_settlement"
        data = audit.measure(events(f"1 {line} site=-1,-1 failed=0", f"2 {line} site=5,5 failed=1"), 1, 10)
        self.assertEqual((data["starts"], data["searches"], data["no_site"], data["failed_tile_chosen"]),
                         (0, 2, 1, 1))


if __name__ == "__main__":
    unittest.main()
