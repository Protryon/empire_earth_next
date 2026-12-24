import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from copper_frontier_tests import line
import copper_woodorders as wood


class SurplusTests(unittest.TestCase):
    def test_repeated_target_counts_do_not_cross_games(self):
        first = dict(seed=7, seat=1, offset=0, trial="pausehome", policy="home", repair_kind="tower",
                     cmd="repair", evidence="loss", target="99", order=100, ms=30100, now="build")
        rows = list(wood.repair_totals([first, dict(first, ms=30101, now="move"),
                                       dict(first, offset=1), dict(first, cmd="gather")]))
        self.assertEqual([r["most_at_one"] for r in rows], [2, 1])
        self.assertEqual([rows[0][k] for k in ("by_loss", "within_30s", "building_at_death")], [2, 1, 1])

    def test_later_loss_can_label_an_unmatched_repair_but_cannot_select_a_job(self):
        events = [
            "EE-AI 114 p1 cp building.lost unit=b_house id=11 | f=0",
            "EE-AI 120 p2 cp building.lost unit=b_dock id=12 | f=0",
            "EE-AI 121 p1 cp building.lost unit=b_guard_tower_bronze id=13 | f=0",
            "EE-AI 124 p1 cp building.lost unit=b_granary id=14 | f=0",
        ]
        losses = wood.building_losses(events, 1, 124)
        job = dict(cmd="repair", target="13", order=115)
        self.assertEqual(wood.repair_evidence(job, {}, losses),
                         dict(repair_site="b_guard_tower_bronze", repair_kind="tower", evidence="loss"))
        for target in ("11", "12", "14"):
            self.assertEqual(wood.repair_evidence(dict(job, target=target), {}, losses)["evidence"], "unknown")
        self.assertEqual(wood.repair_evidence(job, {"13": (91, "b_guard_tower")}, losses)["evidence"], "order")
        self.assertIsNone(wood.repair_evidence(dict(job, cmd="gather"), {}, losses)["repair_kind"])

    def test_repair_site_requires_an_accepted_build_order_by_this_player_before_the_repair(self):
        sites = wood.construction([line("build a=6 b=405 result=ok", 110, cmd=True),
                                   line("build a=6 b=406 result=none", 110, cmd=True),
                                   line("build a=6 b=407 result=ok", 110, seat=2, cmd=True)],
                                  1, 120, {"6": "b_archery_range"})
        self.assertEqual(sites, {"405": (110, "b_archery_range")})
        order = dict(cmd="repair", target="405", order=111)
        self.assertEqual(wood.repair_site(order, sites), "b_archery_range")
        self.assertEqual(wood.repair_site(dict(order, order=103), sites), "unknown")
        self.assertIsNone(wood.repair_site(dict(order, cmd="move"), sites))

    def test_only_screen_named_double_timeouts_and_require_their_logs(self):
        with tempfile.TemporaryDirectory() as d:
            bank = pathlib.Path(d)/"liveore"
            catalog = pathlib.Path(d)/"catalog.csv"
            catalog.write_text("seed,seat,policy,offset,double\n7,1,home,5,1\n7,1,home,0,0\n")
            wanted = wood.double_timeouts(catalog, ["home"])
            with self.assertRaisesRegex(ValueError, "missing"):
                list(wood.screen(bank, ["home"], 1000, wanted))
            for draw in ("00", "05"):
                out = pathlib.Path(d)/"liveore1"/("rnghome"+draw)/"7"
                out.mkdir(parents=True)
                (out/"game.log").write_text(line("cutters.offer worker=23 tree=11 dest=0").replace(
                    " w=0 ", " w=1200 ") + "\n")
            row, = wood.screen(bank, ["home"], 1000, wanted)
            self.assertEqual((row["seed"], row["offset"], row["first_wood"]), (7, 5, 1200))

    def test_match_first_cutter_before_looking_at_the_next_job(self):
        offer = dict(ms=100, worker="23", tree="11", until_ms="230")
        head = line("cutters.offer worker=23 tree=11 dest=0 start=7,8 site=14,15")
        gather = "gather n=1 a=11 first=23 result=ok"
        repair = line("repair n=1 a=13 first=23 result=ok", 122, cmd=True)
        death = "EE-AI 160 p1 next next.death unit=male_citizen x=7 y=5 id=23 killer=2:a:s"
        samples = [line(gather, 100, cmd=True), head, line(gather.replace("n=1", "n=4"), 101, cmd=True),
                   repair, line(gather, 123, cmd=True), death]
        r = wood.first_worker(samples, 1, offer, 190)
        self.assertEqual((r["origin"], r["site"], r["order"], r["cmd"], r["accepted"], r["death"]),
                         ("7,8", "14,15", 122, "repair", 123, 160))
        self.assertIsNone(wood.first_worker(samples, 1, offer, 160)["death"])
        with self.assertRaisesRegex(ValueError, "offer missing"):
            wood.first_worker(samples, 1, dict(offer, worker="24"), 190)

    def test_last_shared_period_starts_after_the_first_refusal_even_when_a_game_ends_early(self):
        self.assertEqual(wood.late_window(11_000_000, 7_000_000), 8_000_000)
        self.assertEqual(wood.late_window(11_000_000, 9_000_000), 9_000_000)
        self.assertEqual(wood.late_window(2_000_000, None), 0)
        with self.assertRaises(ValueError):
            wood.late_window(2_000_000, 2_000_000)

    def test_qualify_only_without_safe_alternative_or_wood_shortage(self):
        offer = line("cutters.offer worker=23 tree=11 dest=0").replace(" w=0 ", " w=1200 ")
        excerpts = [offer, offer.replace("w=1200", "w=1000"), offer.replace("dest=0", "dest=12"),
                    offer.replace("p1", "p2")]
        self.assertEqual(list(wood.qualifying(excerpts, 1, 1000)), [(100, 1200)])
        with self.assertRaises(ValueError):
            list(wood.qualifying([offer.partition(" | ")[0]], 1, 1000))

    def test_screened_control_preserves_seat_and_offset(self):
        trial = dict(arm="paymine", seed="1687", seat="2", offset="10", first_ms="81234")
        stream = [trial, trial | dict(first_ms=""), trial | dict(arm="home")]
        self.assertEqual(list(wood.selected(stream, ["paymine"])), [(1687, 2, "paymine", 10, 81234)])
        for rows in ([trial, trial], [trial | dict(seat="3")], [trial | dict(first_ms="")]):
            with self.assertRaises(ValueError):
                list(wood.selected(rows, ["paymine"]))

    def test_requires_offer_for_same_worker_and_tree_while_danger_active(self):
        offer = line("cutters.offer worker=23 tree=11 dest=0")
        pause = line("cutters.pause worker=23 tree=11 wood=1001 surplus=1000 until_ms=101")
        row, = wood.signals([offer, pause], 1)
        self.assertEqual(row["tree"], "11")
        for bad in ([offer, pause, pause], [offer.replace("dest=0", "dest=9"), pause],
                    [offer, pause.replace("23", "31")], [offer, pause.replace("1001", "1000")],
                    [offer, pause.replace("101", "100")]):
            with self.assertRaises(ValueError):
                list(wood.signals(bad, 1))

    def test_follow_worker_through_individual_orders_only(self):
        assign = line("gather n=1 a=41 first=25 result=ok", 10, cmd=True)
        event = "EE-AI 44 p1 next next.death unit=female_citizen x=5 y=7 id=25 killer=2:a:s now=move"
        for change in ("move n=2 a=52 first=25 result=ok", "stop n=1 a=52 first=25 result=fail"):
            rows = [assign, line(change, 30, cmd=True), event]
            row, = wood.deaths(rows, 1, 44, 45)
            self.assertEqual((row["cmd"], row["target"], row["order"]), ("gather", "41", 10))
        stop = line("stop n=1 a=9 first=25 result=ok", 37, cmd=True)
        row, = wood.deaths([assign, stop, event], 1, 0, 45)
        self.assertEqual(row["cmd"], "stop")
        for bad in (event.replace("x=5 y=7", "x=-10000 y=-10000"), event.replace("44", "45"),
                    event.replace("2:a", "1:a"), event.replace("female_citizen", "domestic_wolf")):
            self.assertFalse(list(wood.deaths([assign, bad], 1, 0, 45)))


if __name__ == "__main__":
    unittest.main()
