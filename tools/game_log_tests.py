"""Check playtest notes against interleaved game and AI trace lines."""
import contextlib
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import game_log


class LogTests(unittest.TestCase):
    def test_deletes_require_verified_ids_and_preserve_the_raw_death_lines(self):
        # The first ID died in combat immediately before the AI deleted three others.
        deaths = [f"EE-AI 300 p2 next next.death unit=citizen x=5 y=3 d=8 killer=1:spear:s now=farm id={i}\n"
                  for i in (99, 1, 2, 3)]
        cmd = "EE-AI 300 p2 next next.cmd delete n=3 ids=56cf37ab first=1 result=ok reason=none\n"
        self.assertEqual(game_log.selection_hash([1, -2, 5]), "a530c209")
        flagged = list(game_log.with_deletions(iter([*deaths, cmd])))
        self.assertEqual([line for line, _ in flagged], [*deaths, cmd])
        self.assertEqual([flag for _, flag in flagged], [False, True, True, True, False])
        for change in ("p2", "300", "first=1", "ids=56cf37ab", "result=ok", "n=3"):
            rows = game_log.with_deletions([*deaths, cmd.replace(change, "x")])
            self.assertFalse(any(flag for _, flag in rows), change)
        for incomplete in [deaths[1:], deaths[2:] + [cmd], [*deaths[:-1], deaths[-1].replace(" id=3", ""), cmd],
                           [*deaths, "EE-GAME 300 p1 note text=example\n", cmd]]:
            self.assertFalse(any(flag for _, flag in game_log.with_deletions(incomplete)))
        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            log.write_text("".join([*deaths, cmd]))
            args = ["game_log.py", str(log), "--citizen-losses", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
        self.assertEqual(report["ai_lines"], 5)
        self.assertEqual([row["unit"] for row in report["deleted_citizens"]], [1, 2, 3])
        self.assertEqual(len(report["citizen_losses"]), 1)
        self.assertIn("p2 deleted 3 citizens", stdout.getvalue())

    def test_peak_losses_use_rolling_windows_and_recorded_incidents(self):
        def event(t, inc, now="move", player=2):
            return (f"EE-AI {t} p{player} next next.death unit=citizen x=1 y=2 d=3 epoch=2 "
                    f"killer=1:spear:s doing=wood now={now} hit=400 {inc}\n")

        with tempfile.TemporaryDirectory() as d:
            log = Path(d) / "game.log"
            log.write_text(event(29000, "inc=3") + event(59000, "inc=0") + event(31000, "inc=3", "build")
                           + event(31000, "") + event(32000, "inc=3", player=4) + event(91000, "inc=3"))
            losses = []
            game_log.read(log, citizen_losses=losses)
        result = game_log.citizen_loss_summary(losses, 2)
        self.assertEqual(result["peaks"]["30s"], dict(total=3, moving=2, first_ms=29000, last_ms=31000))
        self.assertEqual(result["peaks"]["60s"], dict(total=4, moving=3, first_ms=29000, last_ms=59000))
        self.assertEqual(result["largest_incident"], dict(id=3, total=3, moving=2, first_ms=29000, last_ms=91000))
        self.assertEqual(game_log.citizen_loss_summary(losses, 2, 31000)["largest_incident"]["total"], 2)
        unknown = [e for e in losses if e["incident"] is None]
        self.assertIsNone(game_log.citizen_loss_summary(unknown, 2)["largest_incident"])
        empty = game_log.citizen_loss_summary(losses, 2, 100)
        self.assertEqual(empty["peaks"]["30s"], dict(total=0, moving=0, first_ms=None, last_ms=None))
        with self.assertRaises(ValueError):
            game_log.worst_loss_window(losses, 0)

    def test_workforce_uses_full_samples_and_elapsed_time(self):
        def sample(ms, iron, income):
            return ms, dict(gather=f"3/0/0/0/{iron}", got=f"1/0/0/0/{income}")

        samples = [sample(20, 12, 99), sample(30010, 6, 77), sample(60010, 0, 9),
                   sample(120010, 4, 5), sample(150010, 9, 63)]
        window = game_log.workforce_summary(samples, 30000, 120000)
        self.assertEqual((window["start_ms"], window["end_ms"]), (30010, 120010))
        self.assertEqual((window["intervals"], window["no_metal_samples"]), (2, 1))
        self.assertEqual(window["resources"]["iron"],
                         dict(first=6, last=4, rises=4, falls=6, mean_gatherers=2.33,
                              empty_samples=1, gathered=14, per_min=9.33, per_gatherer_min=4.0))
        self.assertIsNone(window["resources"]["gold"]["per_gatherer_min"])
        self.assertIsNone(game_log.workforce_summary(samples, 150000, 180000))
        self.assertIsNone(game_log.workforce_summary(samples, 200000, 250000))

    def test_workforce_command_reports_seats_independently_of_timeline(self):
        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            fields = ("epoch=2 citizens=12 idle=0 build=0 army=1 buildings=3 towers=0 "
                      "stock=0/0/0/0/3000 lost=0/0/0 lost_by=0/0/0")
            log.write_text("".join(
                f"EE-GAME {ms} p{p} sample {fields} gather=0/0/0/0/6 got=0/0/0/0/{p * 15}\n"
                for ms in (30015, 60015, 90015) for p in (1, 2)))
            args = ["game_log", str(log), "--workforce", "0.5", "1.5", "--every", "10", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            result = json.loads(out.read_text())[0]["workforce"]
        self.assertEqual(result["1"]["resources"]["iron"]["gathered"], 30)
        self.assertEqual(result["2"]["resources"]["iron"]["gathered"], 60)
        self.assertIn("neither metal staffed for 0/2 samples", stdout.getvalue())

    def test_refunds_cannot_raise_mining_rates_or_timeline_income(self):
        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            fields = ("epoch=3 citizens=10 idle=0 build=0 army=3 buildings=2 towers=1 "
                      "stock=0/0/0/0/0 gather=0/0/0/3/0 lost=0/0/0 lost_by=0/0/0")
            log.write_text("".join(
                f"EE-GAME {ms} p1 sample {fields} got=0/0/0/{credit}/0 collected_total=0/0/0/{total}/0\n"
                for ms, credit, total in [(100, 45, 300), (30000, 74, 309), (75100, 21, 330)]))
            args = ["game_log", str(log), "--workforce", "0", "1", "--every", "1", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report = json.loads(out.read_text())[0]
        workforce = report["workforce"]["1"]
        gold = workforce["resources"]["gold"]
        self.assertEqual(workforce["income_source"], "collected_total")
        self.assertEqual((gold["credited"], gold["gathered"], gold["per_gatherer_min"]), (95, 30, 8))
        self.assertIn("other credits 65", stdout.getvalue())
        rows = report["players"]["1"]["timeline"]
        self.assertEqual(rows[0]["income_source"], "baseline")
        self.assertEqual(rows[1]["income_per_min"][3], 24)

    def test_no_collection_counter_in_older_logs(self):
        samples = [(0, dict(gather="0/0/0/2/0", got="0/0/0/85/0")),
                   (60000, dict(gather="0/0/0/2/0", got="0/0/0/17/0"))]
        self.assertEqual(game_log.workforce_summary(samples, 0, 60000)["income_source"], "got")
        samples[0][1]["collected_total"] = "0/0/0/100/0"
        samples[1][1]["collected_total"] = "0/0/0/20/0"
        with self.assertRaisesRegex(ValueError, "collection counters"):
            game_log.workforce_summary(samples, 0, 60000)

    def test_training_limit_samples_do_not_count_as_attacks(self):
        attacks = {}

        def add(ms, rate, order="0/1", resource="iron"):
            game_log.record_attack(attacks, f"EE-AI {ms} p2 next next.print classic_lua army.limit "
                                   f"type=spear order={order} resource={resource} value=570 per_min={rate} minutes=8 | f=9")

        for order in ("0", "1/1", "0/2/3", "x/2"):
            add(1, 30, order)
        add(2, -1)
        self.assertEqual(attacks, {})
        add(3651816, 64)
        add(3682461, 78, "1/2")
        add(4000000, 0, resource="food")
        for details in ("type=spear", "type=spear wait_s=-1", "type=spear wait_s=89"):
            game_log.record_attack(attacks, f"EE-AI 4281443 p2 next next.print classic_lua army.guard {details}")
        self.assertEqual(attacks[2]["groups"], {})
        self.assertEqual(attacks[2]["raids"], [])
        self.assertEqual(attacks[2]["guard_orders"], [dict(ms=4281443, unit="spear", wait_s=89)])
        self.assertEqual(attacks[2]["limits"][1], dict(ms=3682461, unit="spear", resource="iron",
                                                        allowed=1, requested=2, value=570, per_min=78, minutes=8))
        with contextlib.redirect_stdout(io.StringIO()) as out:
            game_log.print_attacks(attacks)
        self.assertIn("iron limited training in 2 samples", out.getvalue())
        self.assertIn("570 committed at 64/min (8.9 min)", out.getvalue())
        self.assertIn("no recent income", out.getvalue())

    def test_attacks_separate_requests_and_first_orders_from_raids(self):
        def event(ms, p, text):
            return f"EE-AI {ms} p{p} next next.print classic_lua army.{text} | f=50 w=80 s=0 g=0 i=0\n"

        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            log.write_text(
                "EE-GAME 5 p1 chat text=army.raid sent=70\n"
                + event(10, 2, "attack id=7 kind=0 mission=2 target=1 size=44 held=2 slots=33 sea=215 air=0")
                + event(10, 2, "attack id=8 kind=0 mission=2 target=1 size=44 held=0 slots=9 sea=215 air=0 navy")
                + event(11, 2, "task id=3 mission=3 aid at=20,90 units=6")
                + event(12, 2, "defend id=4 kind=1 mission=1 target=1 size=15 held=1 slots=14")
                + event(13, 2, "release id=7 filled=13 cancelled=22")
                + event(14, 2, "task id=7 mission=2 territory at=100,60 units=12")
                + event(15, 2, "task id=7 mission=2 territory at=65,63 units=10")
                + event(16, 1, "task id=7 mission=2 naval at=10,40 units=3 navy")
                + event(17, 2, "raid sent=31 enemy=1 town=63,72 pool=2")
                + event(18, 2, "raid escape id=14 units=30")
                + event(19, 2, "raid done ms=2 sent=31 back=24 why=fled task=retreat")
                + event(20, 2, "push sent=27 enemy=1 at=16,23")
                + event(21, 2, "push back why=home ms=1 sent=27 alive=26")
                + event(22, 2, "raid sent=")
                + event(23, 2, "task id=8 mission=2 navy at=3,4 units=")
            )
            args = ["game_log", str(log), "--attacks", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
        self.assertEqual(report["chat"][0]["text"], "army.raid sent=70")
        first, second = (report["attacks"][str(p)] for p in (1, 2))
        self.assertEqual(first["groups"]["7"]["first_task"], {"ms": 16, "units": 3})
        self.assertNotIn("plan", first["groups"]["7"])
        self.assertEqual(first["raids"], [])
        self.assertEqual(set(second["groups"]), {"7", "8"})
        land, navy = second["groups"].values()
        self.assertEqual(land["domain"], "land")
        self.assertEqual(land["plan"], dict(ms=10, held=2, slots=33, target=1, source="attack"))
        self.assertEqual(land["release"], dict(ms=13, filled=13, cancelled=22))
        self.assertEqual(land["first_task"], dict(ms=14, units=12))
        self.assertEqual(navy["domain"], "navy")
        self.assertNotIn("first_task", navy)
        self.assertEqual(second["raids"], [dict(ms=17, sent=31, enemy=1)])
        self.assertEqual(second["pushes"], [dict(ms=20, sent=27, enemy=1)])
        self.assertIn("p2 land group 7", stdout.getvalue())
        self.assertIn("no attack task recorded", stdout.getvalue())

    def test_attacks_are_opt_in_and_ignore_unrelated_or_incomplete_lines(self):
        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            log.write_text(
                "EE-AI 0 p1 next next.print other army.raid sent=7 enemy=2\n"
                "EE-AI 1 p2 next next.print classic_lua army.attack kind=0 target=1 none\n"
                "EE-AI 2 p2 next next.print classic_lua army.push look n=35\n"
                "EE-AI 3 p2 next next.print classic_lua army.attack id=9 kind=0 mission=2 target=1 held=4 slots="
            )
            for flags in ([], ["--attacks"]):
                args = ["game_log", str(log), "--json", str(out), *flags]
                with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(game_log.main(), 0)
                report, = json.loads(out.read_text())
                if flags:
                    self.assertEqual(report["attacks"], {})
                else:
                    self.assertNotIn("attacks", report)

    def test_assembly_can_refill_and_only_attack_rosters_credit_damage(self):
        def sample(t, msg):
            return f"EE-AI {t} p1 next next.print {msg} | f=0\n"

        plan = "classic_lua army.attack id=7 kind=0 mission=2 target=2 size=50 held=0 slots=50 str=2 carriers=0"
        defending = "group id=7 task=defend state=fighting units={} str=10 x=4 y=4 tx=4 ty=4 lost={}"
        attacking = "group id=7 task=attack state=fighting units=1 str=10 x=30 y=4 tx=33 ty=4 lost=11"
        hit = "EE-AI {} p1 combat hit source=50 victim=71 owner=2 x=34 y=4 hp=25 | f=0\n"
        with tempfile.TemporaryDirectory() as root:
            path, out = Path(root) / "game.log", Path(root) / "report.json"
            path.write_text(
                sample(100, plan)
                + sample(200, defending.format(9, 0))
                + sample(250, "group gone id=7 task=defend lost=9")
                + sample(300, "group gone id=7 task=defend lost=11")
                + sample(350, defending.format(1, 11))
                + hit.format(400)
                + sample(500, "classic_lua army.task id=7 mission=2 territory at=33,4 units=1")
                + sample(600, attacking)
                + sample(600, "group.roster id=7 home=4,4 units=50")
                + hit.format(625)
                + sample(700, "group gone id=7 task=attack lost=12")
                + hit.format(750)
            )
            args = ["game_log", str(path), "--attacks", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
        group = report["attacks"]["1"]["groups"]["7"]
        self.assertEqual(group["assembly"], dict(ms=350, peak=9, units=1, lost=11, state="fighting"))
        self.assertEqual(group["first_task"], dict(ms=500, units=1))
        self.assertEqual(group["attack_samples"], dict(ms=600, units=1, fighting=True, near_goal=True,
                                                      departure_ms=600, damage=25, objective_damage=25))
        self.assertEqual(group["empty_ms"], 700)
        self.assertIn("11 lost, peak observed 9", stdout.getvalue())
        self.assertIn("25 HP traced from samples, 25 near target", stdout.getvalue())

    def test_first_order_roster_covers_a_short_fight_and_stops_at_next_task_or_sample(self):
        def event(t, msg):
            return f"EE-AI {t} p2 next next.print {msg} | f=0\n"

        def hit(t, source, x=8):
            return f"EE-AI {t} p2 combat hit source={source} victim=302 owner=1 x={x} y=9 hp=12 | f=0\n"

        for stop in ("group gone id=3 task=attack lost=5",
                     "classic_lua army.task id=3 mission=2 territory at=15,10 units=1",
                     "group id=3 task=attack state=fighting units=1 str=6 x=4 y=5 tx=8 ty=9 lost=4"):
            with self.subTest(stop=stop), tempfile.TemporaryDirectory() as root:
                log = Path(root) / "game.log"
                log.write_text(
                    event(0, "classic_lua army.attack id=3 kind=0 mission=2 target=1 size=12 held=0 slots=12 carriers=0")
                    + hit(10, 101)
                    + event(100, "classic_lua army.task id=3 mission=2 territory at=8,9 units=2")
                    + event(100, "classic_lua army.roster id=3 lost=3 at=8,9 units=101")
                    + event(100, "classic_lua army.roster id=3 lost=3 at=8,9 units=102")
                    + hit(110, 101) + hit(120, 102, 35) + hit(125, 103)
                    + event(200, stop)
                    + hit(210, 101)
                )
                attacks = {}
                game_log.read(log, attacks=attacks)
                game_log.attack_samples(log, attacks, 210)
                group = attacks[2]["groups"][3]
                self.assertEqual(group["on_order"], dict(lost=3, target=(8, 9), members=[101, 102],
                                                         damage=24, objective_damage=12))
                self.assertEqual("attack_samples" in group, stop.startswith("group id="))

    def test_short_or_duplicate_order_rosters_do_not_claim_full_coverage(self):
        for members in ("8", "8,8", "8,"):
            with self.subTest(members=members), tempfile.TemporaryDirectory() as root:
                log = Path(root) / "game.log"
                log.write_text(
                    "EE-AI 1 p1 next next.print classic_lua army.attack id=4 kind=0 mission=2 target=2 "
                    "size=12 held=0 slots=12 carriers=0 | f=0\n"
                    "EE-AI 2 p1 next next.print classic_lua army.task id=4 mission=2 territory at=8,9 units=2 | f=0\n"
                    f"EE-AI 2 p1 next next.print classic_lua army.roster id=4 lost=9 at=8,9 units={members}"
                )
                attacks = {}
                game_log.read(log, attacks=attacks)
                game_log.attack_samples(log, attacks, 2)
                self.assertNotIn("on_order", attacks[1]["groups"][4])

    def test_attack_without_roster_does_not_report_zero_damage(self):
        def event(t, msg):
            return f"EE-AI {t} p4 next next.print {msg} | f=0\n"

        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            log.write_text(
                event(10, "classic_lua army.attack id=2 kind=0 mission=2 target=1 size=5 held=1 slots=4 carriers=0")
                + event(20, "classic_lua army.task id=2 mission=2 territory at=50,40 units=1")
                + event(30, "group id=2 task=attack state=moving units=1 str=5 x=5 y=6 tx=50 ty=40 lost=0")
                + "EE-AI 30 p4 next next.print group.roster id=2 home=5,6 units=67,"
            )
            attacks = {}
            game_log.read(log, attacks=attacks)
            game_log.attack_samples(log, attacks, 30)
        group = attacks[4]["groups"][2]
        self.assertNotIn("assembly", group)
        self.assertNotIn("empty_ms", group)
        self.assertEqual(group["attack_samples"], dict(ms=30, units=1, fighting=False, near_goal=False))

    def test_citizen_losses_keep_killer_and_action_at_death_per_seat(self):
        with tempfile.TemporaryDirectory() as root:
            log, out = Path(root) / "game.log", Path(root) / "report.json"
            log.write_text(
                "EE-AI 10 p2 next next.death unit=citizen x=4 y=9 d=0 killer=1:spear:s doing=gold now=move\n"
                "EE-AI 20 p2 next next.death unit=citizen x=0 y=8 d=12 killer=1:spear:s doing=move now=farm\n"
                "EE-GAME 21 p1 note text=check defense\n"
                "EE-AI 25 p11 cp unit.death unit=citizen x=2 y=2 d=24 killer=2:spear:s\n"
                "EE-AI 30 p2 next next.death unit=citizen x=1 y=2 d=13 killer=11:galley:n now=move\n"
                "EE-AI 40 p2 next next.death unit=citizen x=1 y=2 d=25 killer=11:galley:n now=idle\n"
                "EE-AI 50 p2 next next.death unit=citizen x=-1 y=2 d=3 killer=1:citizen:c\n"
                "EE-AI 60 p2 next next.death unit=citizen killer=1:citizen:c now=move\n"
                "EE-AI 70 p2 next next.death unit=citizen x=-10000 y=-10000 d=14199 killer=1:spear:s now=idle\n"
            )
            args = ["game_log", str(log), "--citizen-losses", "--fields", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
        self.assertEqual(report["notes"][0]["text"], "check defense")
        self.assertIn("p2 lost 6 land citizens", stdout.getvalue())
        self.assertIn("p2 had 1 off-map citizen", stdout.getvalue())
        self.assertEqual(report["off_map_citizens"], [dict(player=2, ms=70, last_attacker=1)])
        self.assertIn("0–12 tiles from town, 2 killed, 1 moving", stdout.getvalue())
        self.assertIn("1 with unknown action", stdout.getvalue())
        losses = report["citizen_losses"]
        self.assertEqual([e["ms"] for e in losses], [10, 20, 25, 30, 40, 50, 60])
        self.assertEqual((losses[3]["killer_player"], losses[3]["d"]), (11, 13))
        self.assertNotIn("x", losses[5])
        summary = report["citizen_loss_summary"]
        self.assertEqual(summary["11"]["bands"]["land_combat_13_24"]["unknown_action"], 1)
        self.assertEqual(summary["2"]["killers"], {"spear": 2, "galley": 2, "citizen": 2})
        self.assertEqual([v["total"] for v in summary["2"]["bands"].values()], [2, 1, 1, 2])
        early = game_log.citizen_loss_summary(losses, 2, 30)
        self.assertEqual((early["total"], early["moving"]), (3, 2))

    def test_only_complete_other_player_kills_in_ai_trace(self):
        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            log.write_text(
                "EE-GAME 10 p2 chat text=next.death unit=citizen killer=1:spear:s\n"
                "EE-AI 11 p2 next next.print next.death unit=citizen killer=1:spear:s\n"
                "EE-AI 12 p2 next next.death unit=boat killer=1:galley:n\n"
                "EE-AI 13 p2 next next.death unit=citizen killer=0:wolf:o\n"
                "EE-AI 14 p2 next next.death unit=citizen killer=2:spear:s\n"
                "EE-AI 15 p2 next next.death unit=citizen x=-10000 y=-10000 d=14195 killer=-1:-:-\n"
                "EE-AI 15 p2 next next.death unit=citizen x=-10000 y=-10000 d=14195 killer=1:spear:s hit=500\n"
                "EE-AI 16 p2 next next.death unit=citizen killer=1:spear:"
            )
            losses, removed = [], []
            _, _, _, _, _, count, chat = game_log.read(log, citizen_losses=losses, off_map=removed)
        self.assertEqual((count, len(chat), losses), (7, 1, []))
        self.assertEqual(removed, [dict(ms=15, player=2, last_attacker=k) for k in (-1, 1)])
        with contextlib.redirect_stdout(io.StringIO()) as stdout:
            game_log.print_citizen_losses({})
        self.assertIn("No land citizen kills", stdout.getvalue())

    def test_replants_and_staffing_are_distinct_and_keep_both_seats(self):
        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            out = Path(root) / "report.json"
            log.write_text(
                "EE-GAME 0 p0 start seed=888 local=1\n"
                "EE-GAME 100 p1 granary x=90 y=57 planted=7\n"
                "EE-GAME 12000 p1 granary x=90 y=57 planted=1\n"
                "EE-AI 13000 p2 next next.print classic_lua granary.site x=30 y=40 plots=8\n"
                "EE-GAME 30000 p2 fields granaries=1 built=5 unfinished=3 staffed=4\n"
                "EE-GAME 60000 p2 fields granaries=1 built=6 unfinished=2 staffed="
            )
            args = ["game_log", str(log), "--fields", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
            self.assertEqual(report["field_summary"]["1"]["initial_plots"], 7)
            self.assertEqual(report["field_summary"]["1"]["sites_7_plus"], 1)
            self.assertEqual(report["field_summary"]["2"]["granary_sites"], 0)
            self.assertEqual(report["field_summary"]["2"]["staffed_farm_samples"], 4)
            first, second, sample = report["fields"]
            self.assertEqual([first["planted"], second["planted"]], [7, 1])
            self.assertEqual((first["player"], sample["player"]), (1, 2))
            self.assertIn("staffed=4/5 empty=1 unfinished=3", stdout.getvalue())

    def test_deferrals_have_a_separate_count_and_do_not_supply_previews(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "match.log"
            path.write_text(
                "EE-AI 100 p1 next next.print classic_lua granary.defer plots=2 | f=2200\n"
                "EE-AI 200 p2 next next.print classic_lua granary.defer plots=1\n"
                "EE-AI 300 p1 next next.print classic_lua granary.defer plots=2\n"
                "EE-GAME 400 p1 granary x=5 y=7 planted=6\n"
                "EE-AI 500 p2 next next.print classic_lua granary.defer plots="
            )
            events = []
            game_log.read(path, fields=events)
        self.assertEqual(len(events), 4)
        self.assertEqual(game_log.field_summary(events, 1, 299)["granary_deferrals"], 1)
        self.assertEqual(game_log.field_summary(events, 1, 300)["granary_deferrals"], 2)
        self.assertEqual(game_log.field_summary(events, 2)["granary_sites"], 0)
        summary = game_log.field_summary(events, 1)
        self.assertEqual((summary["granary_sites"], summary["initial_plots"], summary["granary_previews"]), (1, 6, 0))
        with contextlib.redirect_stdout(io.StringIO()) as stdout:
            game_log.print_fields(events)
        self.assertIn("p2 deferred Granary (plots=1)", stdout.getvalue())
        self.assertIn("p1 Granary deferrals=2", stdout.getvalue())

    def test_previews_belong_to_the_next_planting_for_that_seat_and_tile(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "match.log"
            path.write_text(
                "EE-AI 90 p1 next next.print classic_lua granary.site x=2 y=9 plots=3\n"
                "EE-AI 100 p1 next next.print classic_lua granary.site x=2 y=9 plots=7 | f=10\n"
                "EE-AI 150 p2 next next.print classic_lua granary.site x=2 y=9 plots=5\n"
                "EE-GAME 200 p1 granary x=9 y=2 planted=7\n"
                "EE-GAME 300 p2 granary x=2 y=9 planted=5\n"
                "EE-GAME 900 p1 granary x=2 y=9 planted=6\n"
                "EE-GAME 999 p1 granary x=2 y=9 planted=1\n"
                "EE-AI 1000 p1 next next.print classic_lua granary.site x=1 y=3 plots=8\n"
                "EE-GAME 2001 p1 granary x=1 y=3 planted=2\n"
                "EE-AI 2100 p1 next next.print classic_lua granary.site x=3 y=3 plots=0\n"
                "EE-GAME 3100 p1 granary x=3 y=3 planted=0\n"
                "EE-AI 3200 p1 next next.print classic_lua granary.site x=2 y=2 plots="
            )
            events = []
            game_log.read(path, fields=events)
        self.assertEqual([e.get("preview") for e in events], [None, 5, 7, None, None, 0])
        early = game_log.field_summary(events, 1, 899)
        self.assertEqual(early["granary_previews"], 0)
        summary = game_log.field_summary(events, 1)
        self.assertEqual((summary["granary_previews"], summary["matching_previews"]), (2, 1))
        self.assertEqual((summary["granary_sites"], summary["initial_plots"]), (4, 15))
        self.assertEqual(game_log.field_summary(events, 2)["matching_previews"], 1)
        with contextlib.redirect_stdout(io.StringIO()) as stdout:
            game_log.print_fields(events)
        self.assertIn("planted 6 new plots (preview 7)", stdout.getvalue())
        self.assertIn("1/2 previews matched", stdout.getvalue())

    def test_cramped_sites_explain_when_the_town_can_wait(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "match.log"
            path.write_text(
                "EE-AI 100 p1 next next.print classic_lua granary.defer plots=2 "
                "food=3390 need=3390 orders=750 batch=750 advance=2640 | f=3390\n"
                "EE-AI 200 p2 next next.print classic_lua granary.site x=37 y=46 plots=3 "
                "food=3706 need=3768 orders=520 batch=600 advance=3168 | f=3706\n"
                "EE-AI 300 p1 next next.print classic_lua granary.site x=37 y=46 plots=3 empty=0\n"
                "EE-GAME 500 p1 granary x=37 y=46 planted=3\n"
                "EE-GAME 600 p2 granary x=37 y=46 planted=2\n"
                "EE-GAME 700 p2 granary x=37 y=46 planted=1\n"
                "EE-AI 800 p1 next next.print classic_lua granary.defer plots=1 food=3300 need=\n"
            )
            events = []
            game_log.read(path, fields=events)
        delay, full, short, replant, partial = events
        self.assertEqual(delay["budget"]["need"], 3390)
        self.assertEqual(full["empty_at_order"], 0)
        self.assertNotIn("budget", full)
        self.assertEqual(short["budget"], dict(food=3706, need=3768, orders=520, batch=600, advance=3168))
        self.assertEqual((short["preview"], short["planted"]), (3, 2))
        self.assertNotIn("budget", replant)
        self.assertNotIn("budget", partial)
        self.assertEqual(game_log.field_summary(events, 2)["initial_plots"], 2)
        with contextlib.redirect_stdout(io.StringIO()) as stdout:
            game_log.print_fields(events)
        self.assertIn("0 empty fields at order", stdout.getvalue())
        self.assertIn("8+ empty fields, food 3706/3768 needed to wait", stdout.getvalue())
        self.assertIn("orders 750, batch 750, advance 2640", stdout.getvalue())

    def test_around_local_notes_and_normal_chat(self):
        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "game.log"
            out = Path(root) / "report.json"
            log.write_text(
                "EE-GAME 0 p0 start seed=888 local=1\n"
                "EE-AI 100 p2 next next.print too early\n"
                "EE-GAME 1234 p1 chat text=hello = hello\n"
                "EE-AI 1300 p2 next next.print classic_lua army.raid sent=6\n"
                "EE-GAME 1500 p1 note text=check mill → north\n"
                "EE-GAME 2500 p1 order verb=attack\n"
                "EE-GAME 2501 p1 order verb=move\n"
            )
            args = ["game_log", str(log), "--around", "1", "--json", str(out)]
            with patch.object(sys, "argv", args), contextlib.redirect_stdout(io.StringIO()) as stdout:
                self.assertEqual(game_log.main(), 0)
            report, = json.loads(out.read_text())
            self.assertIn("00:01.500", stdout.getvalue())
            self.assertNotIn("citizen_loss_summary", report)
            self.assertNotIn("citizen_losses", report)
            self.assertEqual(report["head"]["seed"], "888")
            self.assertEqual(report["notes"][0]["text"], "check mill → north")
            self.assertEqual(report["chat"][0]["ms"], 1234)
            self.assertEqual(report["chat"][0]["text"], "hello = hello")
            self.assertEqual(report["ai_lines"], 2)
            self.assertEqual(len(report["context"]), 4)
            self.assertIn("raid sent=6", report["context"][1])

    def test_first_planting_counts_zeroes_and_respects_the_sample_boundary(self):
        events = [dict(player=1, event="granary", x=x, y=8, planted=n, ms=t)
                  for x, n, t in [(5, 0, 1), (5, 8, 2), (6, 3, 3), (7, 7, 4), (8, 8, 5)]]
        s = game_log.field_summary(events, 1, 4)
        self.assertEqual((s["granary_sites"], s["initial_plots"], s["sites_7_plus"], s["sites_3_or_less"]),
                         (3, 10, 1, 2))

    def test_no_markers_means_no_context(self):
        self.assertEqual(list(game_log.nearby(None, [], 30)), [])


if __name__ == "__main__":
    unittest.main()
