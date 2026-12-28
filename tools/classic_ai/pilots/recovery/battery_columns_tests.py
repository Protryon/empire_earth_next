"""Check membership, timing and battle credit for a column with ranged siege."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import battery_columns as c


def note(at, text):
    return f"EE-AI {at} p1 next next.print classic_lua {text} | f=10 w=20 s=30 g=40 i=50"


class Columns(unittest.TestCase):
    orders = [
        note(100, "army.attack id=3 mission=2 size=75"),
        note(109, "army.raid sent=15 enemy=2"),
        note(112, "army.release id=3 filled=2 cancelled=73"),
        note(120, "army.march id=3 n=2 at=1 ids=1:gun_siege04_catapult"),
        note(120, "army.march id=3 n=2 at=2 ids=2:inf04_phalanx"),
        note(131, "army.raid sent=11 enemy=2"),
    ]

    @staticmethod
    def measure(lines, end=600120):
        return list(c.columns(lines, 1, end, {}))

    def test_departure_tie_goes_to_previous_party(self):
        column, = self.measure(self.orders)
        self.assertEqual([column[k] for k in ("requested", "early_ms", "wait_ms", "raid_delta_ms",
                                             "party", "members", "guns", "others")],
                         [75, 112, 20, -11, 15, 2, 1, 1])

    def test_clock_starts_with_departure_and_excludes_exactly_ten_minutes(self):
        hits = [f"EE-AI {t} p1 combat hit source=1 victim=11 owner=2 hp=9" for t in (119,120,600119,600120)]
        column, = self.measure(self.orders + hits)
        self.assertEqual((column["gun_damage"], column["observed_ms"]), (18, 600000))
        column, = self.measure(self.orders + hits, 140)
        self.assertEqual((column["gun_damage"], column["observed_ms"]), (9, 21))

    def test_reject_ambiguous_dispatch_or_release(self):
        for extra in (self.orders[:1], self.orders[1:2], self.orders[2:3]):
            with self.assertRaises(ValueError):
                self.measure(self.orders + extra)
        with self.assertRaisesRegex(ValueError, "missing"):
            self.measure(self.orders[1:])
        with self.assertRaisesRegex(ValueError, "muster"):
            self.measure(self.orders[:-1], 119)

    def test_stale_roster_and_dispatch_without_ranged_weapon_are_excluded(self):
        for unit in ("-", "gun_siege02_ram"):
            self.assertEqual(self.measure([s.replace("gun_siege04_catapult", unit) for s in self.orders]), [])
        with self.assertRaisesRegex(ValueError, "partial"):
            self.measure(self.orders[:4])

    def test_defenders_reassigned_to_attack_keep_their_original_request(self):
        for why, mission in (("counter", 3), ("defend", 1)):
            lines = [note(95, "army.attack kind=0 target=2 none"),
                     note(96, "army.wonder attack id=3 player=2 sent=0 race=1"),
                     note(99, f"army.{why} id=3 kind=1 mission={mission} target=2 size=24 held=0 slots=24"),
                     note(100, "army.task id=3 mission=2 territory at=21,22 units=2")]
            column, = self.measure(lines + self.orders[1:])
            self.assertEqual((column["origin"], column["mission"], column["requested"], column["wait_ms"]),
                             (why, mission, 24, 21))
            with self.assertRaisesRegex(ValueError, "duplicate"):
                self.measure(lines + self.orders)

    def test_no_nearby_raid_is_required(self):
        column, = self.measure([s for s in self.orders if "army.raid" not in s and "army.release" not in s])
        self.assertEqual([column[k] for k in ("early_ms", "raid_delta_ms", "party")], [None]*3)


if __name__ == "__main__":
    unittest.main()
