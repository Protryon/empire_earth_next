"""Purchases must follow the matching order and windows must stay paired."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_defenders as study

COMMAND = "next next.cmd train n=1 a=10 b=1 first=30 result=ok reason=none | f=100 w=20 s=0 g=70 i=0"
ARGS = "class=bow army=2 queued=1 age=3 strength=30 threat=40"
ALT = study.MARKER+"guard.other "+ARGS+" tech=10 paid=70 blocked=pike"
LAND = study.MARKER+"guard.land "+ARGS
RELIEF = study.MARKER+"relief.train class=bow tech=10 army=2 cost=30 income=60"


def purchases(log, player="standin"):
    return list(study.orders_paid(["EE-AI 60 p2 "+entry for entry in log], 2, player, 60, {10: ("bow", 70)}))


class Defenders(unittest.TestCase):
    def test_orders(self):
        payment, = purchases([COMMAND, ALT])
        self.assertEqual((payment["blocked"], payment["price"], payment["producer"]), ("pike", 70, 30))
        second, = purchases([COMMAND, RELIEF, LAND], "landguard")
        self.assertEqual((second["after"], second["queued"]), ("100/20/0/70/0", 1))
        self.assertIsNone(second["blocked"])
        for invalid in ([COMMAND, ALT, COMMAND, ALT], [ALT], [COMMAND.replace("ok", "refused"), ALT],
                        [COMMAND, ALT.replace("70", "90")], [COMMAND, ALT.replace("army=2", "army=4")],
                        [COMMAND, ALT.replace("threat=40", "threat=30")], [COMMAND, ALT.replace("pike", "bow")]):
            with self.assertRaises(ValueError):
                purchases(invalid)
        for invalid in ([COMMAND, LAND], [COMMAND, RELIEF, LAND.replace("queued=1", "queued=0")],
                        [COMMAND, RELIEF.replace("income=60", "income=59"), LAND]):
            with self.assertRaises(ValueError):
                purchases(invalid, "landguard")

    def test_second_producer_must_have_one_other_active_land_order(self):
        note = ALT.replace("guard.other", "guard.second")+" land=1 active=1"
        row, = purchases([COMMAND, note], "second")
        self.assertEqual((row["land"], row["active"]), (1, 1))
        for bad in (note.replace("active=1", "active=0"), note.replace("land=1", "land=2"),
                    note.replace("active=1", "active=2"), ALT):
            with self.assertRaises(ValueError):
                purchases([COMMAND, bad], "second")

    def test_interval(self):
        log = [f"EE-AI {t} p2 next next.view epoch=3 army={n}/{strength} threat=30 | f=0"
               for t, n, strength in [(100, 2, 200), (101, 0, 0), (102, 1, 10), (103, 4, 120)]]
        row = study.exposure(log, 2, 100, 102)
        self.assertEqual((row["views"], row["soldiers"], row["exposed"], row["outmatched"]), (2, 1, 1, 2))
        with self.assertRaises(ValueError):
            study.exposure(log+log, 2, 100, 102)

    def test_inactive_offsets_still_count(self):
        games, windows = [], []
        for seed in ("1", "2"):
            for offset in ("0", "5"):
                for arm in ("home", "trial"):
                    row = dict(seed=seed, seat="1", offset=offset, policy=arm, sample_ms="600020",
                               roll_ms="10", draws="", order_ms="")
                    if offset == "5":
                        if arm == "trial":
                            row["order_ms"] = "20"
                        windows.append(row | dict(phase="first", trial="trial", views=1, exposed=0,
                                                  outmatched=0, soldiers=1, power=1, pressure=1,
                                                  vacant=0, miners=3, dead=int(arm == "home")*2, kills=0,
                                                  deposits=10, enemy_deposits=10))
                    games.append(row)
        result = {r["metric"]: r for r in study.differences(games, windows, "home", "trial")}
        self.assertEqual(result["first_dead"]["mean"], -1)
        self.assertEqual(result["first_dead"]["zero_mean"], 0)
        with self.assertRaises(ValueError):
            list(study.differences(games, windows[:-1], "home", "trial"))


if __name__ == "__main__":
    unittest.main()
