"""Verify mirrored Classic outcomes, receipts and matched Copper draws."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_confirm as confirm


def order(ms=150, player=1):
    prefix = f"EE-AI {ms} p{player} next "
    return [prefix+text+" | f=120 w=20 s=0 g=0 i=100" for text in (
        "next.cmd attack n=3 a=182 b=0 ids=da81 first=211 result=ok reason=none",
        "next.print classic_lua militia.intercept sent=3 at=35,18 raiders=6",
        "next.print classic_lua militia.approach id=182 at=35,18 raiders=6 nearby=2 available=5 idle=2 ready=4",
    )]


def games():
    for seed in (1241, 1242):
        for seat in (1, 2):
            for arm in ("home", "call"):
                for i in confirm.OFFSETS:
                    yield dict(seed=str(seed), seat=str(seat), policy=arm, offset=str(i), roll_ms="200",
                               draws="/".join(str(j) for j in range(i)), sample_ms="300", end_ms="350", result="cap")


class Confirm(unittest.TestCase):
    def test_mirrored_matches_use_only_the_tested_script_and_receipt(self):
        for name, module, notice in (("nearhand", "lib/groups.lua", None), ("fed", "civ.lua", "repair.supply"),
                                     ("mining", "research.lua", "mining.request"),
                                     ("paymine", "research.lua", "mining.request"), ("livegun", "units.lua", None)):
            run = SimpleNamespace(seat=2, seconds=9000)
            with self.subTest(name=name), patch.object(confirm.panel.audit, "load", return_value=run) as load, \
                    patch.object(confirm.panel, "score", return_value=([], [1])) as score:
                with self.assertRaisesRegex(ValueError, "clock difference"):
                    list(confirm.compare(Path("test"), 1665, 2, name))
                self.assertEqual([(c.args[2], c.args[3], c.args[4]) for c in load.call_args_list],
                                 [(arm, scripts, offset) for arm, scripts in (("home", ()), (name, (module,)))
                                  for offset in confirm.OFFSETS])
                score.assert_called_once_with([run]*8, "home", observation=notice)

    def test_sensitivity_pairs_the_combined_metal_and_the_extended_result(self):
        rows = list(games())
        for row in rows:
            row.update({k: 0 for k in confirm.influence.METRICS})
            row.update(order_ms="", deposited_gold=40, deposited_iron=70)
            if row["policy"] == "call" and row["seat"] == "1" and row["seed"] == "1241":
                row.update(order_ms="220", deposited_gold=60, deposited_iron=65)
                if row["offset"] == "1":
                    row.update(result="win")
            if row["policy"] == "home" and row["seat"] == "1" and row["seed"] == "1241" and row["offset"] == "1":
                row.update(final_result="loss", final_ms="600", verified_ticks="2", verified_events="3")
        groups = confirm.verify(rows, [1241, 1242], "call")
        records = {r["metric"]: r for r in confirm.sensitivity(groups, "call", ["metal"])}
        self.assertEqual(records["metal"]["acted_pairs"], 4)
        self.assertEqual(records["metal"]["mean"], 3.75)
        self.assertEqual(records["metal"]["median_map"], 3.75)
        self.assertEqual(records["metal"]["median_pair"], 0)
        self.assertEqual(records["metal"]["median_acted"], 15)
        self.assertEqual(records["loss"]["weakest"], -0.25)
        self.assertEqual(records["win"]["mean"], 1/16)

    def test_tower_and_other_building_losses_on_both_sides(self):
        row = dict(seed=4, policy="shade", seat=2, sample_ms=100, military_cost=60, lost_army=1,
                   enemy_military_cost=90, enemy_lost_army=1)

        def death(time, seat, name, kind):
            return (f"EE-AI {time} p{seat} cp unit.death unit={name} x=3 y=6 d=12 goal=move "
                    f"killer={3-seat}:guard:{kind} kd=3 id=8 last=6 | f=3 w=5")

        lines = [death(91, 2, "spear", "t"), death(100, 1, "horse", "b"), death(101, 2, "horse", "s")]
        costs = {"spear": 60, "horse": 90}
        totals = confirm.military(lines, row, costs, set())
        self.assertEqual({k: v for k, v in totals.items() if v},
                         dict(military_to_tower=60, enemy_military_to_building=90))
        for key in ("lost_army", "enemy_military_cost"):
            with self.assertRaises(ValueError):
                confirm.military(lines, row | {key: 0}, costs, set())

    def test_mirrored_control_keeps_commands_and_ticks(self):
        with TemporaryDirectory() as d:
            roots = [Path(d)/name for name in ("one", "two")]
            for seat, root in enumerate(roots, 1):
                folder = root/"rnghome00/1241"
                folder.mkdir(parents=True)
                (folder/"ticks").write_text("CT 1\n")
                (folder/"game.log").write_text(
                    f"EE-AI 112 p{seat} next next.print classic_lua rng.copper count=0\n"+order()[0]+"\n")
            row, = confirm.controls(roots, [1241])
            self.assertEqual(row, dict(seed=1241, mirrored_ticks=1, events_p1=2))
            with self.assertRaises(ValueError):
                list(confirm.controls([roots[0], roots[0]], [1241]))
            (folder/"ticks").write_text("CT 2\n")
            with self.assertRaises(ValueError):
                list(confirm.controls(roots, [1241]))
            (folder/"ticks").write_text("CT 1\n")
            (folder/"game.log").write_text(order(151)[0]+"\n")
            with self.assertRaises(ValueError):
                list(confirm.controls(roots, [1241]))

    def test_accepted_and_selected_are_separate(self):
        lines = order() + order(160, 2) + order(9200) + order(24000)
        scored = confirm.calls(lines, 1, 12000)
        self.assertEqual(scored, dict(calls=2, accepted=6, selected=8, within_30s=1, same_target=1, within_8_tiles=1))
        self.assertEqual(confirm.calls(lines, 2, 159)["calls"], 0)

    def test_approach_requires_matching_attack_and_thresholds(self):
        a, b, c = order()
        for lines in ([b, c], [a, c], [a, b], [a, b, a, b, c], [a, b, c, c],
                      [a, b, c.replace("150", "152")], [a, b, c.replace("id=182", "id=181")]):
            with self.subTest(lines=lines), self.assertRaises(ValueError):
                confirm.calls(lines, 1, 200)
        for old, new in [("sent=3", "sent=4"), ("result=ok", "result=failure"), ("ready=4", "ready=2"),
                         ("nearby=2", "nearby=3"), ("raiders=6", "raiders=5"), ("idle=2", "idle=1"),
                         ("idle=2", "idle=6"), ("available=5", "available=3")]:
            with self.subTest(field=old), self.assertRaises(ValueError):
                confirm.calls([s.replace(old, new) for s in (a, b, c)], 1, 200)

    def test_maps_and_offsets_must_be_complete(self):
        rows = list(games())
        self.assertEqual(len(confirm.verify(rows, [1241, 1242], "call")), 2)
        for partial in (rows[:-1], rows[8:], rows + rows[:1], rows[:16], rows[:-1]+[dict(rows[-1], seed=1243)]):
            with self.assertRaises(ValueError):
                confirm.verify(partial, [1241, 1242], "call")

    def test_different_opening_is_allowed_only_for_the_dog(self):
        rows = list(games())
        for row in rows:
            if row["policy"] == "call":
                row["roll_ms"] = "201"
        with self.assertRaises(ValueError):
            confirm.verify(rows, [1241, 1242], "call")
        for change in ("shade", "jobpay", "weapons"):
            with self.assertRaises(ValueError):
                confirm.verify([dict(r, policy=change) if r["policy"] == "call" else r for r in rows],
                               [1241, 1242], change)
        for row in rows:
            if row["policy"] == "call":
                row["policy"] = "draft"
        self.assertEqual(len(confirm.verify(rows, [1241, 1242], "draft")), 2)

    def test_only_verify_a_necessary_continuation(self):
        rows = list(games())
        follow = dict(final_result="loss", final_ms="380", verified_ticks="312", verified_events="531")
        rows[0].update(follow)
        with self.assertRaises(ValueError):
            confirm.verify(rows, [1241, 1242], "call")
        rows[4]["result"] = "loss"
        self.assertEqual(len(confirm.verify(rows, [1241, 1242], "call")), 2)
        for patch in (dict(verified_events="0"), dict(final_ms="350"), dict(final_result="")):
            with self.assertRaises(ValueError):
                confirm.verify([rows[0] | patch]+rows[1:], [1241, 1242], "call")


if __name__ == "__main__":
    unittest.main()
