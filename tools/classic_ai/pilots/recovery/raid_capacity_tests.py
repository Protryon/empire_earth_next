"""Keep departure inventory tied to the actual order and roster."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import raid_capacity as capacity


def event(ms, message):
    return f"EE-AI {ms} p1 next next.print classic_lua {message} | f=1"


def observation():
    return ("strategy.battery n=20 enemy=2 town=1 threat=0 fort=1 army=38 owned=0 paid=0 "
            "asked=1 name=gun_siege04_catapult works=1 idle=1 ready=1 afford=1 advance=1000 "
            "wood=150/150/90/0 gold=1200/150/180/1100")


def party():
    ids = ",".join(map(str, range(1, 21)))
    return [event(10, f"party.sent id=5 phase=3 n=20 members={ids}"),
            event(10, "army.raid sent=20 enemy=2 guns=0"),
            event(20, "army.raid done back=20 why=time")]


class CapacityTests(unittest.TestCase):
    def test_same_tick_only_own_seat_and_within_cutoff(self):
        lines = [event(10, observation()).replace(" p1 ", " p2 "), event(10, observation()),
                 *party(), event(22, observation())]
        r, = capacity.measure(lines, 1, 21)
        self.assertEqual((r["state"], r["protected"], r["asked"], r["short"]), ("reserved", "gold", 1, ""))
        self.assertEqual(r["offer_gold"], "1200/150/180/1100")
        self.assertEqual(r["offer_food"], "")

    def test_empty_before_busy_and_held_before_missing(self):
        record = capacity.raid_transfers.parties.game_log.kv(observation())
        for fields, result in [({"paid": 1}, "training"), ({"owned": 1, "paid": 2}, "elsewhere"),
                               ({"works": 0, "idle": 0}, "no_producer"), ({"idle": 0}, "busy"),
                               ({"ready": 0}, "unavailable"), ({"afford": 0}, "short"),
                               ({"wood": "130/150/140/0"}, "short"), ({"advance": 500}, "available")]:
            r = capacity.supply(record | fields, {"sent": 20, "guns": 0})
            self.assertEqual(r["state"], result)
        r = capacity.supply(record | {"owned": 2}, {"sent": 20, "guns": 1})
        self.assertEqual(r["state"], "equipped")

    def test_must_have_one_inventory_per_eligible_raid(self):
        obs = event(10, observation())
        for lines in [party(), [obs], [obs, obs, *party()], [event(9, observation()), *party()],
                      [obs.replace("n=20", "n=21"), *party()], [obs.replace("idle=1", "idle=2"), *party()],
                      [obs.replace("150/150/90", "150/0/90"), *party()]]:
            with self.assertRaises(ValueError):
                list(capacity.measure(lines, 1, 100))

    def test_observer_must_match_every_tick(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            panel = []
            for label, tick in [("normal", "a"), ("observer", "b")]:
                d = root / "1" / f"1-{label}"
                d.mkdir(parents=True)
                (d / "ticks").write_text(tick)
                panel.append(dict(seed="1", seat="1", sample_ms="20", policy=label))
            with self.assertRaisesRegex(ValueError, "changed"):
                list(capacity.report(root, panel))


if __name__ == "__main__":
    unittest.main()
