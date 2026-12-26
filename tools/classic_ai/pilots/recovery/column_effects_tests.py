"""Do not compare different groups, targets, times or random draws."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import column_effects as effects


class Effects(unittest.TestCase):
    def setUp(self):
        self.games = []
        self.fights = []
        for i, policy in enumerate(("home", "other")):
            game = dict(seed="15", seat="2", order_ms="750", count="1", draws="9", policy=policy,
                        sample_ms="300750", end_ms="310000", result="cap")
            self.games.append(game | {k: str(20-i) for k in effects.FINAL})
            for sec in effects.PERIODS:
                self.fights.append(game | {k: "1" for k in effects.MATCH} | {k: str(i) for k in effects.FIGHT}
                                   | dict(seconds=str(sec), observed_ms=str(1000*min(sec, 300)),
                                          complete=str(int(sec <= 300)), moving=str(2+5*i), lost="20",
                                          killed=str(20+i)))

    def test_withdrawals_keep_the_same_gun_and_both_individuals(self):
        fights = []
        for i, case in enumerate(self.games):
            for sec in effects.WITHDRAWAL_PERIODS:
                fights.append(case | {k: "2" for k in effects.WITHDRAWAL_MATCH}
                              | {k: str(1-i) for k in effects.WITHDRAWAL_FIGHT}
                              | dict(seconds=str(sec), observed_ms=str(1000*sec),
                                     lost="20", killed=str(21-i)))
        row, = effects.join(self.games, fights, withdrawals=True)
        self.assertEqual((row["s30_first_dead"], row["s30_original_first_dead"]), (-1, 1))
        self.assertEqual((row["s60_exchange"], row["s300_lead_dead"], row["observed_ms"]), (-1, -1, 300000))
        for k in (*effects.WITHDRAWAL_MATCH, "observed_ms", "draws"):
            with self.subTest(k=k), self.assertRaises(ValueError):
                list(effects.join(self.games, fights[:-1]+[fights[-1] | {k: "11"}], withdrawals=True))

    def test_sign_time_and_identity(self):
        row, = list(effects.join(self.games, self.fights[::-1]))
        self.assertEqual((row["s60_dead"], row["s300_exchange"], row["s900_towers"]), (1, 1, 1))
        self.assertEqual((row["land_combat_deaths"], row["observed_ms"]), (-1, 300000))
        self.assertEqual((row["engines_moved"], row["formation_moved"]), ("2", "7"))
        for i, data in enumerate(self.fights):
            data.update(target_down=str(int(i == 4)), lead_damage="10", battery_damage="12")
        row, = list(effects.join(self.games, self.fights))
        self.assertEqual((row["s300_target_down"], row["s300_lead_damage"]), (1, 0))
        self.assertNotIn("formation_moved", row)

    def test_reject_mixups(self):
        for bad in ("draws", "observed_ms", "count", "target", "seat", "group", "before_dead",
                    "before_guns_lost", "killed", "complete", "march_ms", "policy"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                list(effects.join(self.games, [self.fights[0] | {bad:"27"}] + self.fights[1:]))
        for data in (self.fights[:-1], self.fights*2, self.fights + [self.fights[1] | {"seat":"1"}]):
            with self.assertRaises(ValueError):
                list(effects.join(self.games, data))
        self.games[1]["end_ms"] = "300749"
        with self.assertRaises(ValueError):
            list(effects.join(self.games, self.fights))


if __name__ == "__main__":
    unittest.main()
