"""Tests for trace attribution in the hospital experiment."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hospital
import hospital_trial


def event(at, msg, seat=2):
    return f"debugstring EE-AI {at} p{seat} {msg} | f=0"


SEND = "next next.print classic_lua hospital.send id=12 group=1 site=3 hp=5 max=20 d2=10"
HEAL = "next next.print classic_lua hospital.finish id=12 reason=healed near=1 ms=5000 gain=13"
HIT = "combat hit source=12 victim=55 owner=3 x=1 y=1 hp=4"


class HospitalTests(unittest.TestCase):
    def test_worker_deletions_require_death_command_and_reason_together(self):
        death = "next next.death unit=citizen x=1 killer=-1:-:- doing=wood"
        delete = "next next.cmd delete n=2 a=0 result=ok reason=none"
        reason = "next next.print classic_lua army.kill citizens=2 surplus=2"
        lines = [
            event(10, death), event(10, death.replace("citizen", "boat")),
            event(10, delete), event(10, reason), event(10, reason),
            event(20, death), event(20, death.replace("-1:", "3:")),
            event(20, delete), event(20, reason.replace("kill ", "kill naval ")),
            event(30, death), event(30, delete.replace("ok", "refused")), event(30, reason),
            event(40, death), event(41, delete), event(41, reason),
            event(50, death, 3), event(50, delete), event(50, reason),
            event(60, death), event(60, delete), event(60, reason),
        ]
        result = hospital.inspect(lines, 2, until_ms=50)
        self.assertEqual(result["worker_deletions_surplus"], 2)
        self.assertEqual(result["worker_deletions_fleet"], 1)
        self.assertEqual(result["lost_citizens"], 0)

    def test_same_unit_can_recover_twice(self):
        data = hospital.inspect([
            event(0, HIT), event(30000, SEND), event(35000, HEAL),
            event(36000, HIT), event(37000, HIT), event(68000, SEND), event(73000, HEAL),
            event(74000, HIT, 3), event(75000, SEND), event(76000, HIT),
        ], 2)
        self.assertEqual(data["sent"], 3)
        self.assertEqual(data["recent_hit"], 1)
        self.assertEqual(data["hit_again"], 1)
        self.assertEqual(data["pending"], 1)
        self.assertEqual(data["healed_near"], 2)
        self.assertEqual(data["hp_gained"], 26)
        self.assertEqual(data["damage"], 16)

    def test_deaths_exclude_pathpoints_and_ships(self):
        units = ["arch03_simple_bowman", "inf03_maceman", "cav03_horseman", "pathpoint", "s04_bronze_galley"]
        lines = [event(0, f"cp unit.death unit={name} x=0") for name in units]
        self.assertEqual(hospital.inspect(lines, 2)["land_deaths"], 3)

    def test_early_death_on_long_route(self):
        lines = [event(0, SEND.replace("d2=10", "d2=401")),
                 event(5000, "next next.print classic_lua hospital.finish id=12 reason=dead near=0 ms=5000 gain=0")]
        data = hospital.inspect(lines, 2)
        self.assertEqual(data["dead_in_5s"], 1)
        self.assertEqual(data["short_completed"], 0)

    def test_withdrawals_by_starting_health(self):
        low = SEND.replace("hp=5", "hp=4")
        data = hospital.inspect([event(0, low), event(5000, HEAL),
                                 event(6000, SEND), event(11000, HEAL),
                                 event(12000, low)], 2)
        self.assertEqual(data["hp_le20_completed"], 1)
        self.assertEqual(data["hp_le20_healed"], 1)
        self.assertEqual(data["hp_gt20_completed"], 1)
        self.assertEqual(data["hp_gt20_healed"], 1)
        self.assertEqual(data["pending"], 1)

    def test_earlier_retreat_band_excludes_exactly_forty_percent(self):
        exact = SEND.replace("hp=5", "hp=8")
        early = SEND.replace("hp=5", "hp=9")
        data = hospital.inspect([event(0, exact), event(5000, HEAL),
                                 event(6000, early), event(11000, HEAL)], 2)
        self.assertEqual(data["hp_gt20_completed"], 2)
        self.assertEqual(data["hp_gt40_completed"], 1)
        self.assertEqual(data["hp_gt40_healed"], 1)

    def test_income_and_defense_by_seat(self):
        lines = [
            event(100, "cp income got=10/0/0/6/0 gatherers=2/0/0/1/0"),
            event(200, "cp income got=0/4/7/0/1 gatherers=0/1/3/0/1"),
            event(200, "cp income got=99/0/0/0/0 gatherers=99/0/0/0/0", 3),
            event(200, "cp losses citizens=6 buildings=2 other=1 citizens_by_distance=1/2/3 citizens_by_killer=4/0/2"),
            event(300, "next next.print classic_lua hospital.cover group=12 troops=5"),
        ]
        sample = hospital.inspect(lines, 2)
        self.assertEqual(sample["income"], 28)
        self.assertEqual(sample["samples"], 2)
        self.assertEqual(sample["gatherer_samples"], 8)
        self.assertEqual([sample[k] for k in ("near_town", "mid_town", "far_town")], [1, 2, 3])
        self.assertEqual((sample["by_player"], sample["unknown"]), (4, 2))
        self.assertEqual((sample["fallbacks"], sample["escorts"]), (1, 5))

    def test_purchase_costs_exclude_stock(self):
        sample = hospital.inspect([
            event(1, "cp spend soldiers=30/0/0/0/10 citizens=50/0/0/0/0 | f=888"),
            event(2, "cp spend soldiers=40/10/0/0/0 citizens=0/0/0/0/0"),
        ], 2)
        self.assertEqual(sample["spent_soldiers"], 90)
        self.assertEqual(sample["spent_citizens"], 50)
        self.assertNotIn("spent_f", sample)

    def test_matched_window_leaves_unfinished_orders_pending(self):
        loss = "cp losses citizens=2 buildings=1 other=0 citizens_by_distance=0/1/1 citizens_by_killer=2/0/0"
        screen = "next next.print classic_lua hospital.screen worker=10 enemy=3 d2=36"
        lines = [event(5, SEND), event(6, screen, 3), event(7, screen), event(8, loss),
                 event(9, HEAL), event(10, loss)]
        sample = hospital.inspect(lines, 2, until_ms=8)
        self.assertEqual(sample["screen_samples"], 1)
        self.assertEqual(sample["pending"], 1)
        self.assertEqual((sample["lost_citizens"], sample["lost_buildings"]), (2, 1))

    def test_multi_policy_window(self):
        control = dict(seed=40, verified_ticks=100, sha256="save", start_ms=10, end_ms=300)
        trials = [dict(control, end_ms=t) for t in (350, 200, 500)]
        self.assertEqual(hospital_trial.horizon([control, *trials]), 200)
        trials[0]["sha256"] = "other"
        with self.assertRaises(ValueError):
            hospital_trial.horizon([control, *trials])

    def test_duplicate_retreat_is_invalid(self):
        with self.assertRaises(ValueError):
            hospital.inspect([event(0, SEND), event(100, SEND)], 2)

    def test_intercept_is_distinct_from_fallback(self):
        sample = hospital.inspect([
            event(1, "next next.print classic_lua hospital.press group=7 ready=6 enemies=1"),
            event(2, "next next.print classic_lua hospital.post group=7 troops=2 worker=4 enemy=8"),
            event(3, "next next.print classic_lua hospital.cover group=7 troops=3"),
        ], 2)
        self.assertEqual(sample["press_decisions"], 1)
        self.assertEqual((sample["intercepts"], sample["guards"]), (1, 2))
        self.assertEqual((sample["fallbacks"], sample["escorts"]), (1, 3))

    def test_tower_losses_by_activity_at_first_hit(self):
        line = "next next.death unit=citizen x=5 y=7 d=20 epoch=4 killer=3:b_guard_tower_bronze:t kd=4 doing=iron now=move"
        sample = hospital.inspect([event(1, line), event(2, line.replace("citizen", "boat")),
                                   event(3, line.replace(":t ", ":s ")), event(4, line, 3),
                                   event(5, line)], 2, until_ms=4)
        self.assertEqual(sample["tower_citizen"], 1)
        self.assertEqual(sample["tower_boat"], 1)
        self.assertEqual(sample["tower_task_iron"], 1)
        self.assertEqual(sample["tower_task_move"], 0)

    def test_tower_decisions_and_idle_share(self):
        sample = hospital.inspect([
            event(1, "cp stats epoch=3 pop=55 cap=400 limit=400 citizens=40 idle=5 free=22"),
            event(2, "next next.print classic_lua tower.note x=8 y=7 radius=6"),
            event(3, "next next.print classic_lua tower.skip kind=stone site=0 from=1,1"),
            event(4, "next next.print classic_lua tower.skip kind=b_farm site=1 from=9,1"),
            event(5, "cp stats epoch=3 pop=65 cap=400 limit=400 citizens=50 idle=4 free=40"),
            event(6, "next next.print classic_lua tower.recall gather=4 build=3 other=0"),
            event(7, "next next.print classic_lua tower.recall gather=2 build=0 other=1"),
        ], 2)
        self.assertEqual((sample["idle_samples"], sample["citizen_samples"]), (9, 90))
        self.assertEqual((sample["tower_notices"], sample["site_skips"], sample["crossing_skips"]), (1, 1, 1))
        self.assertEqual((sample["recall_gather"], sample["recall_build"], sample["recall_other"]), (6, 3, 1))


if __name__ == "__main__":
    unittest.main()
