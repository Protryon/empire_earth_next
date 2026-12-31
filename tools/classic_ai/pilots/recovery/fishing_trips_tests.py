"""Check individual fishing histories and observation receipts."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fishing_orders as orders
import fishing_trips as trips


def gather(ms, boat=41, fish=8, result="ok"):
    return (f"EE-AI {ms} p2 next next.cmd gather n=1 a={fish} b=0 ids=01234567 "
            f"first={boat} result={result} reason=none | f=11")


def trip(ms, sea=1, water=2, ok=1):
    return (f"EE-AI {ms} p2 next next.print classic_lua fish.trip boat=41 pos=1,1 sea={sea} action=move "
            f"target=-1 dock=9 berth=1,3 coast=1 fish=8 site=2,2 water={water} left=20 ok={ok} | f=11")


class FishingTests(unittest.TestCase):
    def test_confirm_a_boat_from_an_approach_or_retry_without_counting_the_trace_as_an_order(self):
        lines = [gather(1), gather(2, 42), gather(3, 43),
                 "EE-AI 4 p2 next next.print classic_lua fishing.keep boat=41 site=8",
                 "EE-AI 5 p2 next next.print classic_lua fishing.retry boat=42 from=8 to=9",
                 "EE-AI 6 p2 next next.print classic_lua fishing.keep boat=43 site=8"]
        self.assertEqual(list(trips.boats(lines, 5)),
                         [(2, 41, [(1, "gather", 8)]), (2, 42, [(2, "gather", 8)])])

    def test_count_overlapping_returns_and_distinguish_a_switch_from_a_return(self):
        orders = [(i * 15_000, target) for i, target in enumerate([1, 2, 1, 2, 1, 3, 2, 3])]
        self.assertEqual(trips.changes(orders), dict(switches=7, returns=4, alternating=5))
        self.assertEqual(trips.changes([(0, 1), (100, 2), (200, 2), (300, 1), (15_301, 2)]),
                         dict(switches=2, returns=0, alternating=0))

    def test_keep_receipts_between_accepted_orders_and_exclude_rejections(self):
        boat_class = min(trips.local_bank.fishing_classes())
        lines = [gather(1), gather(2, fish=9), gather(3, fish=10, result="refused"),
                 f"EE-AI 4 p2 - deposit unit=41 cls={boat_class} res=2 amount=12 carried=12 bonus=0.000",
                 gather(5)]
        row = trips.trips(next(trips.boats(lines, 5))[2])
        self.assertEqual((row["food"], row["switches"], row["returns"], row["alternating"]), (12, 2, 1, 3))

    def test_identify_a_boat_from_its_later_delivery_or_death(self):
        boat_class = min(trips.local_bank.fishing_classes())
        lines = [gather(2), gather(4, boat=13), gather(5, boat=42), gather(9),
                 f"EE-AI 10 p2 - deposit unit=41 cls={boat_class} res=2 amount=12 carried=12 bonus=0.000",
                 gather(11), gather(12, result="refused"),
                 "EE-AI 13 p2 next next.death unit=boat id=42 killer=1:s04_bronze_frigate:n",
                 "EE-AI 14 p2 next next.death unit=boat id=13 killer=-1:-:-"]
        first, second = trips.boats(lines, 13)
        self.assertEqual(first[:2], (2, 41))
        self.assertEqual(second[:2], (2, 42))
        a, b = trips.trips(first[2]), trips.trips(second[2])
        self.assertEqual((a["food"], a["gather_orders"], a["repeats"], a["orders"]), (12, 3, 1, 2))
        self.assertEqual((b["removed_ms"], b["food"], b["gather_orders"]), (13, 0, 1))

    def test_a_new_fish_a_move_a_deposit_or_a_gap_ends_a_run(self):
        events = [(5, "gather", 1), (6, "gather", 2), (7, "move", None), (8, "gather", 2),
                  (15009, "gather", 2), (30009, "gather", 2), (40009, "gather", 2),
                  (41000, "deposit", 10), (42000, "gather", 2)]
        result = trips.trips(events)
        self.assertEqual((result["repeats"], result["orders"], result["span_ms"]), (2, 3, 25000))
        self.assertEqual(result["resource"], 2)
        with self.assertRaises(ValueError):
            trips.trips([(1, "death", "removed"), (2, "gather", 1)])

    def test_require_two_positive_sea_numbers_and_a_successful_order(self):
        lines = [gather(1), trip(1), gather(2), trip(2, 0), gather(3), trip(3, 2),
                 gather(5, result="refused"), trip(5, ok=0), gather(6), trip(6)]
        result = orders.summary(orders.assignments(lines, 2, 5))
        self.assertEqual(result, dict(accepted=3, unknown=1, disconnected=1, moving=1,
                                      boats=1, spots=1, first_disconnected_ms=1, beyond_30=0))
        self.assertEqual(list(orders.assignments(lines, 1, 5)), [])

    def test_count_far_trips_from_the_selected_dock(self):
        lines = [gather(1), trip(1).replace("site=2,2", "site=31,3"),
                 gather(2), trip(2).replace("site=2,2", "site=31,4")]
        self.assertEqual(orders.summary(orders.assignments(lines, 2, 5))["beyond_30"], 1)

    def test_reject_an_inconsistent_receipt(self):
        for lines in [[trip(1)], [gather(1), trip(3)], [gather(1, boat=42), trip(1)],
                      [gather(1, fish=3), trip(1)], [gather(1), trip(1, ok=0)], [gather(1), trip(1), trip(1)]]:
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                list(orders.assignments(lines, 2, 4))

    def test_paired_counts_require_the_same_seat_and_cutoff(self):
        score = dict(seed="10", seat="1", last_sample_ms="60000", policy="control", fishing_food="12")
        trial = dict(score, policy="fishsea")
        boats = [dict(seed=10, seat=s, food=12, gather_orders=n, repeats=n-1, orders=n,
                      switches=0, returns=0, alternating=0)
                 for s, n in [(1, 30), (2, 120)]]
        with patch.object(trips, "read", return_value=boats) as reader:
            def compare(*inputs):
                return list(trips.comparison(inputs, Path("selfplan"), Path("fishsea")))
            a, b = compare(score, trial)
            reader.assert_called_with(Path("fishsea/10"), 60000)
            self.assertEqual((a["boats"], a["ten"], b["thirty"], b["hundred"], b["peak"]), (1, 1, 1, 0, 30))
            for bad in [dict(trial, seat=2), dict(trial, last_sample_ms=59999),
                        dict(trial, fishing_food=24), score, dict(trial, seed=11)]:
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    compare(score, bad)
        self.assertEqual(trips.totals([])["peak"], 0)


if __name__ == "__main__":
    unittest.main()
