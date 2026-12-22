"""Follow the same workers across a change in retreat orders."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from pilots.recovery import priority, recalls, refuges, retreats, savings


def order(ms, *workers):
    return dict(ms=ms, result="ok", x=8, y=7, pulled=len(workers), workers=list(workers))


class RetreatsTests(unittest.TestCase):
    def test_first_ready_soldier_counts_only_receipts_after_the_probe(self):
        message = ("EE-AI 37 p1 next next.print classic_lua reserve.ready temple=priest n=2 "
                   "soldier=spear count=4 building=111 room=8 | f=40 w=50 s=60 g=70 i=80")
        train = "EE-AI 37 p1 next next.cmd train a=7 result=ok"
        lines = [train, message, train, message.replace("priest", "prophet"),
                 train.replace("p1", "p2"), train.replace("ok", "refused"),
                 train.replace("a=7", "a=9"), train.replace("37", "38")]
        info, counts = priority.first_batch(lines, 1, {"7": "spear", "9": "slinger"})
        self.assertEqual((info["ms"], info["temple"], info["soldier"]), (37, "priest", "spear"))
        self.assertEqual(counts, dict(requested_soldier=1, accepted=2, refused=1, orders="slinger:1/spear:1"))
        self.assertEqual(priority.first_batch(lines, 2, {}), ({}, {}))

    def test_empty_crew_reserve_release_and_first_metal_afterward(self):
        lines = [
            "EE-AI 1 p1 next next.print classic_lua supply.mines kind=iron sites=80:3,4:1:full/81:4,4:0:recent",
            "EE-AI 10 p1 - next.print classic_lua reserve.empty source=militia gold=1/0 iron=6/0 "
            "pending=1 | f=1700 g=300 i=550",
            "EE-AI 12 p2 next next.print classic_lua reserve.release kind=gold share=1000 gold=0 iron=0",
            "EE-AI 14 p1 next next.cmd train a=1074 result=ok",
            "EE-AI 14 p1 next next.print classic_lua reserve.release kind=iron share=1000 gold=0 iron=0",
            "EE-AI 14 p1 next next.cmd train a=3011 result=refused",
            "EE-AI 14 p1 next next.cmd train a=2024 result=ok",
            "EE-AI 15 p1 next next.cmd train a=2024 result=ok",
            "EE-AI 16 p1 next next.cmd gather a=80 result=refused",
            "EE-AI 18 p1 next next.cmd gather a=81 result=ok",
            "EE-AI 20 p1 next next.cmd gather a=80 result=ok",
            "EE-AI 24 p1 - deposit res=6 amount=0",
            "EE-AI 26 p1 - deposit res=6 amount=15",
            "EE-AI 20010 p1 next next.print classic_lua reserve.release kind=gold share=1000 gold=0 iron=0",
        ]
        gold, iron = savings.observe(lines, 1)
        self.assertEqual((gold["metal"], gold["miners"], gold["orders"]), ("gold", 1, 0))
        self.assertIsNone(gold["release_ms"])
        self.assertEqual((iron["metal"], iron["miners"], iron["orders"]), ("iron", 6, 1))
        self.assertEqual((iron["release_ms"], iron["gather_ms"], iron["deposit_ms"]), (14, 18, 26))
        with self.assertRaisesRegex(ValueError, "non-empty"):
            savings.observe([line.replace("gold=0 iron=0", "gold=0 iron=1") for line in lines], 1)
        with self.assertRaisesRegex(ValueError, "changed resource"):
            savings.observe(lines + [lines[0].replace("kind=iron", "kind=gold")], 1)

    def test_playtest_separates_missing_iron_from_spending_gold(self):
        lines = [
            "EE-AI 10 p2 next next.print classic_lua reserve.empty source=danger gold=27/27 iron=12/0 "
            "pending=1 | f=3538 w=38 s=70 g=1306 i=1221",
            "EE-AI 10 p2 next next.print classic_lua reserve.release kind=iron share=1000 pending=1 "
            "gold=27 iron=0 need=99 draw=gold class=priest n=2 | f=3553 w=38 s=70 g=1306 i=1221",
            "EE-AI 10 p2 next next.cmd train a=1076 result=ok | f=3503 w=38 s=70 g=1181 i=1221",
            "EE-AI 10 p2 next next.cmd train a=1076 result=refused | f=3403 w=38 s=70 g=1181 i=1221",
            "EE-AI 11 p2 next next.print classic_lua reserve.release kind=iron share=1000 pending=1 "
            "gold=27 iron=0 need=99 draw=food class=tech n=1",
        ]
        row, = savings.observe(lines, 2, details=True)
        self.assertEqual((row["metal"], row["shortfall"], row["draw"]), ("iron", 99, "gold"))
        self.assertEqual((row["requested"], row["quantity"], row["orders"]), ("priest", 2, 1))
        self.assertEqual((row["net_food"], row["net_gold"], row["net_iron"]), (50, 125, 0))
        accepted = "EE-AI 10 p2 next next.cmd train a=1076 result=ok | f=3453 w=38 s=70 g=1056"
        second, = savings.observe(lines[:3] + [accepted], 2, details=True)
        self.assertEqual((second["orders"], second["net_food"], second["net_gold"]), (2, 100, 250))
        self.assertIsNone(second["net_iron"])
        self.assertIsNone(row["deposit_ms"])
        self.assertFalse(savings.observe(lines, 1, details=True))
        missing, = savings.observe(lines[:1], 2, details=True)
        self.assertIsNone(missing["shortfall"])
        self.assertIsNone(missing["net_food"])
        self.assertEqual(missing["orders"], 0)

    def test_exit_requires_identical_members_and_a_different_confirmed_goal(self):
        control = dict(evacuations=[order(20, 2, 3)])
        new = dict(order(20, 3, 2), x=12)
        change = {"n": "2", "from": "8,7", "to": "12,7"}
        trial = dict(evacuations=[new])
        self.assertEqual(retreats.cohort(control, trial, 20, change, exits=True), {2, 3})
        for last in (dict(new, workers=[2, 4]), dict(new, x=8), dict(new, result="refused")):
            with self.subTest(last=last), self.assertRaises(ValueError):
                retreats.cohort(control, dict(evacuations=[last]), 20, change, exits=True)
        with self.assertRaisesRegex(ValueError, "unexpected reroute"):
            retreats.cohort(control, control, 20, dict(change, to="8,7"), exits=True)

    def test_exit_probe_preserves_focus_and_uses_only_the_changed_seat(self):
        lines = [
            "EE-AI 10 p1 - next.print classic_lua militia.focus at=6,5 nearby=42 pulled=1",
            "EE-AI 10 p1 - next.print classic_lua militia.exit n=1 hit=6,5 from=8,7 to=12,7",
            "EE-AI 10 p1 - next.print classic_lua militia run citizens=1 raiders=3",
            "EE-AI 10 p1 next next.cmd move n=1 a=12 b=7 ids=dc first=2 result=ok",
            "EE-AI 11 p2 - next.print classic_lua militia.exit n=2 hit=6,5 from=8,7 to=12,7",
            "EE-AI 20 p1 - next.print classic_lua militia.exit n=3 hit=6,5 from=8,7 to=12,7",
        ]
        with patch.object(retreats.game_log, "path_lines", return_value=lines):
            report, changes, _ = retreats.observe(Path("trial"), 1, 19, exits=True)
        self.assertEqual([(t, c["n"]) for t, c in changes], [(10, "1")])
        self.assertEqual(report["evacuations"][0]["nearby"], 42)

    def test_shelter_uses_the_order_before_contact_even_if_the_worker_turns_back(self):
        lines = [
            "EE-AI 90 p1 - next.print classic_lua militia run citizens=0 raiders=3",
            "EE-AI 100 p1 - next.print classic_lua militia run citizens=1 raiders=3",
            "EE-AI 100 p1 next next.cmd move n=1 a=30 b=5 ids=dc first=3 result=ok",
            "EE-AI 100 p1 - next.print classic_lua militia.shelter kind=drop at=2,5 to=30,5 "
            "n=1 town=7,5 recent=0 threat=66 class=soldier source=29,5 range=200",
            "EE-AI 5400 p1 next next.cmd move n=1 a=7 b=5 ids=dc first=3 result=ok",
            "EE-AI 7200 p1 next next.death unit=citizen x=12 y=5 d=5 epoch=2 "
            "killer=2:spear:s now=move hit=2100 id=3",
        ]
        row, = refuges.observe(lines, 1)
        self.assertEqual((row["before_contact"], row["before_death"], row["hit_within_5s"]), (1, 0, 1))
        self.assertEqual((row["died_near_hit"], row["died_near_destination"]), (1, 0))
        later, = refuges.observe([line.replace("hit=2100", "hit=2099") for line in lines], 1)
        self.assertEqual(later["hit_within_5s"], 0)
        self.assertEqual(refuges.observe(lines, 2), [])
        with self.assertRaisesRegex(ValueError, "accepted move differ"):
            refuges.observe([line.replace("to=30,5", "to=31,5") for line in lines], 1)
        with self.assertRaisesRegex(ValueError, "multiple shelter"):
            refuges.observe(lines + [lines[3]], 1)

    def test_recall_uses_matching_radius_and_worker_at_both_ends(self):
        lines = [
            "EE-AI 10 p1 - next.print classic_lua militia.zone at=2,7 source=naval flee=8",
            "EE-AI 10 p1 - next.print classic_lua militia.zone at=2,7 source=militia flee=4",
            "EE-AI 20 p1 next next.cmd gather n=1 a=12 b=0 ids=dc first=3 result=ok",
            "EE-AI 20 p1 next next.print classic_lua recall.job worker=3 job=wood at=6,7 target=12 from=1 dest=0",
            "EE-AI 30 p1 next next.print classic_lua recall.site worker=3 at=6,7 town=8,7 zone=2,7 since=10 r2=16",
            "EE-AI 30 p1 next next.cmd move n=1 a=8 b=7 ids=dc first=3 result=ok",
            "EE-AI 30 p1 next next.print classic_lua flee n=1 zones=2",
        ]
        row = recalls.measure(lines, 1)
        self.assertEqual((row["quick"], row["wood"], row["same_tile"], row["militia"]), (1, 1, 1, 1))
        self.assertEqual((row["worker_inside"], row["job_inside"], row["home_inside"]), (1, 0, 0))
        self.assertIsNone(row["no_delivery"])
        self.assertEqual(recalls.measure(lines[2:], 1)["unknown"], 1)
        self.assertEqual(recalls.measure(lines[:3] + lines[4:], 1)["no_job_probe"], 1)
        with self.assertRaisesRegex(ValueError, "accepted moves differ"):
            recalls.measure(lines[:4] + lines[5:], 1)
        with self.assertRaisesRegex(ValueError, "recall location"):
            recalls.measure([line.replace("town=8,7", "town=5,7") for line in lines], 1)

    def test_ship_range_at_the_hit_allows_a_margin_and_covers_the_impact(self):
        def measure(*, worker=9, impact=5, reach=600, action="gather", probe=True, second=False):
            site = f"at={impact},7"
            zone = f"EE-AI 10 p1 - next.print classic_lua militia.zone {site} source=naval flee=8"
            fire = (f"EE-AI 10 p1 - next.print classic_lua recall.fire {site} victim=boat "
                    f"id=14 ship=8 from=0,7 range={reach}")
            return recalls.measure([
                zone,
                fire if probe else "",
                *([zone, fire.replace("ship=8 from=0", "ship=3 from=8")] if second else []),
                "EE-AI 20 p1 next next.cmd gather n=1 a=12 b=0 ids=dc first=3 result=ok",
                f"EE-AI 30 p1 next next.print classic_lua recall.site worker=3 at={worker},7 "
                f"action={action} town=8,7 zone={impact},7 since=10 r2=64",
                "EE-AI 30 p1 next next.cmd move n=1 a=8 b=7 ids=dc first=3 result=ok",
                "EE-AI 30 p1 next next.print classic_lua flee n=1 zones=1",
            ], 1, fire=True)

        row = measure()
        for field in ("naval", "hit_water", "outside_range", "outside_buffer", "outside_gather", "home_closer"):
            self.assertEqual(row[field], 1, field)
        self.assertEqual(measure(worker=6)["outside_range"], 0)
        self.assertEqual(measure(worker=8)["outside_buffer"], 0)
        self.assertEqual(measure(second=True)["outside_buffer"], 1)
        self.assertEqual(measure(impact=9)["outside_buffer"], 0)
        self.assertEqual(measure(action="move")["outside_gather"], 0)
        self.assertEqual(measure(reach=0)["unknown_range"], 1)
        with self.assertRaisesRegex(ValueError, "missing firing ship"):
            measure(probe=False)

    def test_full_games_follow_only_the_changed_seat_to_the_shared_cutoff(self):
        position = dict(seed=8, first_sample_ms=1, last_sample_ms=1900)
        pairs = dict(control=(position, "base"), trial=(position, "second"))
        kept = dict(n="2", kept="1", x="8", y="7")
        reports = [(dict(evacuations=[order(20, 2)]), [(20, kept)], [(50, 3, 15)]),
                   (dict(evacuations=[order(20, 2, 3)]), [], [(50, 2, 15)])]
        with patch.object(retreats, "paired_positions", return_value=[(2, pairs)]), \
                patch.object(retreats, "observe", side_effect=reports) as observe:
            row, = retreats.compare_games([], [8], [])
        self.assertEqual([c.args for c in observe.call_args_list], [("second", 2, 1900), ("base", 2, 1900)])
        self.assertEqual((row["seat"], row["policy"], row["followed_ms"]), (2, "trial", 1880))
        self.assertEqual((row["control_delivered"], row["delivered"]), (0, 15))

    def test_cohort_requires_the_same_decisions_before_the_first_change(self):
        control = dict(evacuations=[dict(order(10, 2, 3), before_death=0), order(20, 2, 3, 5)])
        trial = dict(evacuations=[dict(order(10, 2, 3), before_death=1), order(20, 5)])
        change = dict(n="3", kept="2", x="8", y="7")
        self.assertEqual(retreats.cohort(control, trial, 20, change), {2, 3})
        trial["evacuations"][1] = dict(ms=20, result=None, pulled=0)
        self.assertEqual(retreats.cohort(control, trial, 20, dict(change, kept="3")), {2, 3, 5})
        trial["evacuations"][0]["x"] = 7
        with self.assertRaisesRegex(ValueError, "already differed"):
            retreats.cohort(control, trial, 20, change)

    def test_cohort_rejects_swapped_members_and_unconfirmed_moves(self):
        control = dict(evacuations=[order(20, 2, 3, 5)])
        for last in (order(20, 6), dict(order(20, 5), result="refused"), dict(order(20, 5), y=8),
                     order(20, 2, 3), dict(order(20, 5), workers=None)):
            with self.subTest(last=last), self.assertRaises(ValueError):
                retreats.cohort(control, dict(evacuations=[last]), 20, dict(n="3", kept="2", x="8", y="7"))

    def test_follow_keeps_deaths_to_cutoff_and_deliveries_to_five_minutes(self):
        report = dict(casualties=[dict(worker=2, ms=30100), dict(worker=3, ms=330000), dict(worker=4, ms=200)],
                      evacuations=[order(100, 2, 3), order(101, 2, 4), order(300100, 3), order(300101, 3)])
        loads = [(100, 2, 15), (300, 4, 20), (500, 3, 12), (300100, 3, 11), (300101, 3, 14)]
        self.assertEqual(retreats.follow(report, loads, {2, 3}, 100, 330000),
                         dict(dead_30s=1, dead=2, carriers=1, delivered=23, later_selections=2))
        self.assertEqual(retreats.follow(report, [], {2, 3}, 100, 29000),
                         dict(dead_30s=None, dead=0, carriers=None, delivered=None, later_selections=1))
        report["evacuations"][1]["workers"] = None
        with self.assertRaisesRegex(ValueError, "missing worker list"):
            retreats.follow(report, loads, {2, 3}, 100, 330000)


if __name__ == "__main__":
    unittest.main()
