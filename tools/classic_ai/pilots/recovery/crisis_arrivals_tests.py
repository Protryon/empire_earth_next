"""Check the arrival observer, censoring and command attribution."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import crisis_arrivals as c


def worker(t, ident, initial=0, seat=1):
    return (f"EE-AI {t} p{seat} next next.print classic_lua recruits.worker unit={ident} "
            f"x=38 y=24 initial={initial} | f=1600")


class ArrivalTests(unittest.TestCase):
    def test_tracking_uses_one_seat_and_an_exclusive_upper_bound(self):
        lines = [worker(70, 7), worker(80, 6, initial=1), worker(81, 9, seat=2), worker(80, 8), worker(100, 10)]
        crew = c.worker_positions(lines, 1, 80, 100)
        self.assertEqual(list(crew), [8])
        self.assertEqual(crew[8]["seen_ms"], 0)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            c.worker_positions(lines + [worker(99, 8)], 1, 80, 100)

    def test_initial_orders_damage_and_returns_belong_to_the_worker(self):
        crew = c.worker_positions([worker(80, 7), worker(80, 8)], 1, 80, 150)
        events = [(79, "stop", dict(a="0"), [7]), (80, "gather", dict(a="348"), [7]),
                  (82, "deposit", dict(amount="15"), [7]), (83, "deposit", dict(amount="40"), [9]),
                  (84, "deposit", dict(amount="30"), [7]), (86, "attack", dict(a="980"), [7, 8]),
                  (89, "death", dict(doing="fight", killer="2:bow:s", x="41", y="24"), [8]),
                  (90, "hit", dict(hp="5"), [8])]
        a, b = c.follow_workers(crew, events, 80)
        self.assertEqual((a["order"], a["target"], a["first_order_ms"], a["first_attack_ms"]), ("gather", "348", 0, 6))
        self.assertEqual((a["amount"], a["deposits"], a["first_return_ms"]), (45, 2, 2))
        self.assertEqual((b["order"], b["death_ms"], b["dealt"]), ("attack", 9, 5))
        self.assertIsNone(b["first_return_ms"])
        with self.assertRaisesRegex(ValueError, "after death"):
            c.follow_workers(crew, [(91, "deposit", dict(amount="12"), [8])], 80)

    def test_observer_cannot_replace_an_existing_module(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            text = "".join(needle for needle, _ in c.follow.HOOKS)
            for name in ("source", "oreSlot"):
                (d / (name + ".lua")).write_text(text)
            (d / "rnghome00").mkdir()
            (d / "rnghome00/main.lua").write_text("ordinary")
            c.prepare(d, d)
            c.prepare(d, d)
            probe = d / "rngoreSlotHires00/units.lua"
            self.assertEqual(probe.read_text().count("classic_lua recruits.worker "), 1)
            self.assertEqual((d / "rnghomeHires00/main.lua").read_text(), "ordinary")
            with self.assertRaisesRegex(ValueError, "already watching"):
                c.observe(probe.read_bytes())
            probe.write_text("other")
            with self.assertRaisesRegex(ValueError, "unexpected overlay"):
                c.prepare(d, d)

    def test_remove_only_declared_observer_messages(self):
        with tempfile.TemporaryDirectory() as tmp:
            d = Path(tmp)
            a, b = d / "left", d / "right"
            for path in (a, b):
                path.mkdir()
                (path / "ticks").write_text("same")
                (path / "game.log").write_text("original\n")
            (b / "game.log").write_text(worker(80, 8)+"\noriginal\n")
            c.recruits.exact(a, b, 1, workers=True)
            with self.assertRaisesRegex(ValueError, "history"):
                c.recruits.exact(a, b, 1, places=True)
            with self.assertRaisesRegex(ValueError, "history"):
                c.recruits.exact(a, b, 2, workers=True)


if __name__ == "__main__":
    unittest.main()
