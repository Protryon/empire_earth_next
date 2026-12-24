from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_builders as audit


def notice(t, what, context="next"):
    return f"EE-AI {t} p2 {context} next.print classic_lua {what} | f=900 w=0 s=0 g=0 i=0"


def warn(t, site, at):
    return notice(t, f"field.loss site={site} id=700 at={at} sent={t-8}", "-")


def pause(t, at="18,18"):
    return notice(t, f"field.pause site=900 at={at} source=25 until_ms=120050")


class BuilderTests(unittest.TestCase):
    def test_nearby_thresholds_and_expiry(self):
        earlier = warn(40, 24, "10,10")
        loss = warn(50, 25, "14,14")
        self.assertEqual(audit.notices([loss, pause(60)], 2, 80, "fallow")[:2], (1, 1))
        entries = [earlier, loss, pause(60), pause(90)]
        warnings, holds, first = audit.notices(entries, 2, 80, "twice")
        self.assertEqual((warnings, holds, first[0]), (2, 1, 60))
        for bad in ([earlier, loss, pause(120050)], [loss, pause(60)],
                    [earlier, loss, pause(60, "18,19")],
                    [warn(40, 24, "9,10"), loss, pause(80)]):
            with self.assertRaisesRegex(ValueError, "nearby"):
                audit.notices(bad, 2, 200000, "twice")

    def test_retry_requires_later_dispatch_not_just_later_death(self):
        last = warn(50, 25, "14,14")  # Sent at 42.
        for t in (42, 43):
            lines = [warn(t, 24, "10,10"), last, pause(70)]
            self.assertEqual(audit.notices(lines, 2, 70, "twice")[:2], (2, 1))
            with self.assertRaisesRegex(ValueError, "nearby"):
                audit.notices(lines, 2, 70, "retry")
        self.assertEqual(audit.notices([warn(41, 24, "10,10"), last, pause(70)], 2, 70, "retry")[:2], (2, 1))
        walking = [warn(41, 24, "10,10"), warn(120048, 25, "14,14"),
                   pause(120050).replace("until_ms=120050", "until_ms=240048")]
        self.assertEqual(audit.notices(walking, 2, 120050, "retry")[:2], (2, 1))

    def test_supply_boundary_and_actual_price(self):
        d = "repair.supply staffed=8 price=40 flow=120 stock=200 worker=5 id=99 skip=1"
        self.assertEqual(audit.notices([notice(10, d)], 2, 15, "fed")[:2], (1, 1))
        self.assertEqual(audit.notices([notice(10, d)], 2, 15, "either")[:2], (1, 1))
        self.assertEqual(audit.notices([notice(10, d)], 1, 15, "fed")[:2], (0, 0))
        for thin in (d.replace("120", "119"), d.replace("200", "199"), d.replace("=8", "=7")):
            self.assertEqual(audit.notices([notice(10, thin)], 2, 20, "thin")[:2], (1, 1))
            self.assertEqual(audit.notices([notice(10, thin)], 2, 20, "either")[:2], (1, 1))
            with self.assertRaisesRegex(ValueError, "wrong food"):
                audit.notices([notice(10, thin)], 2, 20, "fed")
        self.assertIsNone(audit.notices([notice(10, d.replace("skip=1", "skip=0"))], 2, 15, "thin")[2])

    def test_same_worker_and_site_have_distinct_outcomes(self):
        commands = [
            "EE-AI 10 p2 next next.cmd repair n=1 a=24 first=8 result=ok",
            "EE-AI 11 p2 next next.cmd repair n=1 a=24 first=7 result=failed",
            "EE-AI 12 p2 next next.cmd repair n=1 a=24 first=9 result=ok",
            "EE-AI 13 p2 next next.cmd repair n=1 a=28 first=8 result=ok",
            "EE-AI 14 p2 - deposit unit=9 res=2 amount=25",
            "EE-AI 16 p2 cp building.lost unit=b_farm id=24 built=0",
            "EE-GAME 17 p2 fields granaries=1 built=6 unfinished=1 staffed=4",
            "EE-AI 20 p2 - deposit unit=4 res=2 amount=10"]
        with TemporaryDirectory() as root, patch.object(audit.victims.worker_orders, "order_summary",
                                                        return_value={}), patch.object(audit.victims, "deaths",
                                                                                     return_value=[]):
            path = Path(root)/"game.log"
            path.write_text("\n".join(commands))
            r = audit.follow(path, 2, 5, 10, 20, dict(id="24", worker="8"))
        self.assertEqual((r["span_ms"], r["repairs"], r["next_repair_ms"]), (10, 2, 2))
        self.assertEqual((r["worker_lost_ms"], r["target_lost_ms"]), (None, 16))
        self.assertEqual((r["samples"], r["staffed"], r["food"]), (1, 4, 25))


if __name__ == "__main__":
    unittest.main()
