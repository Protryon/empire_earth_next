"""Unit, assignment, clock and integrity checks for military loss accounting."""
from collections import Counter
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_battle_losses as losses


def death(time, seat=1, name="horse", dist=12, killer="2:guard:t", actor=7, victim=9):
    return (f"EE-AI {time} p{seat} cp unit.death unit={name} x=3 y=6 d={dist} goal=move "
            f"killer={killer} kd=3 id={victim} last={actor} | f=3 w=5")


def sent(tag="party", members="9,10", size=2, group=3):
    return f"EE-AI 1 p1 next next.print classic_lua {tag}.sent id={group} phase=2 n={size} members={members}"


def read(lines):
    return list(losses.observe(lines, 1, 50, dict(horse=80, priest=50, fleet=180), {"fleet"}))


class BattleLossTest(unittest.TestCase):
    def test_source_distance_and_cost(self):
        records = read([death(1), death(2, dist=13, name="fleet", killer="2:fleet:n"),
                        death(3, dist=24, killer="0:lion:s"), death(4, dist=25, killer="2:horse:s"),
                        death(5, dist=-1, killer="2:wall:b"), death(50, name="priest"), death(51),
                        death(7, name="citizen"), death(8, name="boat"), death(9, name="pathpoint")])
        total = sum((c for _, _, c in records), Counter())
        losses.check(total, dict(military_cost=500, lost_army=6), "")
        self.assertEqual([total[k] for k in ("near", "middle", "far", "missing")], [80, 260, 80, 80])
        self.assertEqual([total[k] for k in ("warship_cost", "other_cost", "support", "other")], [180, 320, 50, 80])
        self.assertEqual([total[k] for k in ("tower", "naval", "troop", "building")], [80, 180, 80, 80])
        with self.assertRaisesRegex(ValueError, "accounting"):
            losses.check(total + Counter(tower=1), dict(military_cost=500, lost_army=6), "")

    def test_live_rosters_and_enemy_credit(self):
        records = read([sent(members="9"), sent(members="10"), death(2),
                        "EE-AI 3 p1 next next.print classic_lua party.swap id=3 old=10 new=77",
                        death(4, 2, killer="1:horse:s", actor=77), death(5, 2, killer="1:horse:s", actor=10),
                        "EE-AI 6 p1 next next.print group gone id=3", death(7, victim=77),
                        sent("push", "11", 1, 4), death(8, victim=11),
                        "EE-AI 9 p1 next next.print classic_lua army.push done ms=8", death(10, victim=11)])
        self.assertEqual([k["raid_tower"] for _, _, k in records], [80, 0, 0, 0, 0, 0])
        self.assertEqual([k["raid"] for _, _, k in records if not k["tower"]], [80, 0])
        self.assertEqual([k["push_tower"] for _, _, k in records], [0, 0, 0, 0, 80, 0])

    def test_prior_departure_yields_to_active_assignment(self):
        events = ["EE-AI 1 p1 next next.print classic_lua army.roster id=22 lost=0 at=2,3 units=9,10",
                  death(2), sent("push", "10", 1), death(3, victim=10)]
        first, second = read(events)
        self.assertEqual(first[2]["departed_tower"], 80)
        self.assertEqual((second[2]["departed_tower"], second[2]["push_tower"]), (0, 80))

    def test_reject_partial_duplicate_or_overlapping(self):
        for bad in ([sent(size=3)], [sent(members="9,9")], [sent(), sent()], [sent(), sent("push"), death(2)]):
            with self.assertRaises(ValueError):
                read(bad)

    def test_clocks(self):
        def game(policy):
            return dict(seed=1, seat=1, offset=5, sample_ms=900000, policy=policy, order_ms=20,
                        military_cost=240, lost_army=3, enemy_military_cost=0, enemy_lost_army=0)
        cases = [game("home"), game("new")]
        log = [death(19), death(20), death(600020)]
        with (patch.object(losses.exchange, "prices", return_value={"horse": 80}),
              patch.object(losses, "classes", return_value=set()),
              patch.object(losses.panel.audit.LOG, "path_lines", return_value=log) as lines):
            rows = list(losses.report(Path("sample"), cases, "home", ["new"]))
            self.assertEqual([r["units"] for r in rows if r["side"] == "own"], [1]*6)
            for bad in (cases[:1], cases+cases):
                with self.assertRaises(ValueError):
                    list(losses.report(Path("sample"), bad, "home", ["new"]))
            lines.side_effect = [log, log[1:]]
            with self.assertRaisesRegex(ValueError, "before"):
                list(losses.report(Path("sample"), cases, "home", ["new"]))


if __name__ == "__main__":
    unittest.main()
