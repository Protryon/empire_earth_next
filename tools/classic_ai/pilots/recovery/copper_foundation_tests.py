"""Check the fixed decision time, the ownership of the seven troops and the draw count."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_foundation as site


def event(body, ms=site.AT):
    return f"EE-AI {ms} p1 next next.print classic_lua {body} | f=0 w=0 s=0 g=0 i=0"


class Point(unittest.TestCase):
    def test_no_probe_on_control_and_no_silent_insertion_failure(self):
        self.assertEqual(site.tag("home", 0), "home")
        self.assertNotEqual(site.tag("home", 1), site.tag("postgoal", 1))
        src = site.ENTRY + b"    return false\nend\n"
        self.assertIn(b"for i = 1, 3 do", site.inject(src, 3))
        for text, count in ((src, 11), (src, 0), (src+src, 1), (b"", 2)):
            with self.assertRaises(ValueError):
                site.inject(text, count)

    def test_turned_down_outpost_then_same_group_to_farms(self):
        refused = event(f"aid.empty town={site.SITE} x=98 y=54")
        relief = event("aid.farms id=18 units=7 x=70 y=72 enemies=9")
        _, row = site.evidence([refused, relief], "farmguard", 0)
        self.assertEqual((row["action"], row["sent_later"]), ("farmguard", 0))
        for case in ([refused], [relief], [refused, relief.replace("x=70", "x=71")]):
            with self.assertRaises(ValueError):
                site.evidence(case, "farmguard", 0)
        with self.assertRaises(ValueError):
            site.evidence([refused, relief], "postgoal", 0)

    def test_group_losses_and_survivors_are_distinct(self):
        def record(t, n):
            label = "gone " if not n else ""
            return (f"EE-AI {t} p1 next next.print group {label}id=18 task=defend "
                    f"units={n} lost={12-n} tx=55 ty=80 | f=0")
        prefix = [record(site.AT-10000, 7), record(site.AT+10000, 6)]
        self.assertEqual(site.defense(prefix)["remaining"], 6)
        full = prefix + [record(site.AT+20000, 0)]
        self.assertEqual(site.defense(full)["observed_ms"], 20000)
        self.assertEqual(site.defense(full)["remaining"], 0)
        moved = full[-1].replace("lost=12", "lost=6")
        with self.assertRaises(ValueError):
            site.defense(prefix+[moved])
        push = event("army.push sent=14 enemy=2", site.AT+20000)
        self.assertEqual(site.defense(prefix+[push, moved])["unlost_at_push"], 6)
        for bad in (prefix[:1], prefix[1:], prefix+[record(site.AT+20000, 7)], full+full[-1:]):
            with self.assertRaises(ValueError):
                site.defense(bad)

    def test_same_draws_and_second_attempt_at_the_foundation(self):
        draw = event("rng.aid n=2 draws=22,65535")
        call = event(f"army.aid id=18 town={site.SITE} units=7")
        denied = event(f"aid.empty town={site.SITE} x=98 y=54")
        original, _ = site.evidence([draw, call], "home", 2)
        other, info = site.evidence([draw, denied, call.replace(str(site.AT), "6057962")], "postgoal", 2)
        self.assertEqual(original, other)
        self.assertEqual(info["sent_later"], 1)
        for events in ([draw, draw, call], [draw, denied], [draw, call.replace("units=7", "units=6")],
                       [draw.replace("65535", "65536"), call], [call], [draw, call.replace("p1", "p2")]):
            with self.assertRaises(ValueError):
                site.evidence(events, "home", 2)


if __name__ == "__main__":
    unittest.main()
