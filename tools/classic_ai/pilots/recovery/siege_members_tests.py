"""Reconcile direct attacks with their admitted IDs and attribute only post-order hits."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import siege_members as m


def selection(ids):
    key = 2166136261
    for unit in ids:
        key = ((key ^ unit)*16777619) & 0xffffffff
    return f"{key:08x}"


def response(t=50, continuing=False):
    ids = [41] if continuing else [41, 32]
    prefix = f"EE-AI {t} p2 next next.print classic_lua "
    hit = "task=attack aim=123" if continuing else "task=idle aim=-1"
    return [
        f"EE-AI {t} p2 next next.cmd attack n={len(ids)} a=123 first=41 ids={selection(ids)} result=ok",
        prefix+f"dispatch.order target=123 roster={','.join(map(str, ids))} at=5,6 hp=36 ranged=0 troops=4",
        prefix+"dispatch.candidate target=123 rank=1 unit=41 name=rider at=6,7 task=move aim=4 hp=29",
        prefix+f"dispatch.candidate target=123 rank=2 unit=32 name=sword at=6,10 {hit} hp=77",
        prefix+"dispatch.candidate target=123 rank=3 unit=51 name=sword at=4,12 task=idle aim=-1 hp=30",
        prefix+"dispatch.enemy target=123 rank=1 unit=123 name=gun at=5,6",
        prefix+"dispatch.enemy target=123 rank=2 unit=122 name=guard at=5,14",
        prefix+f"siege.respond target=123 type=gun sent={len(ids)} cavalry=1 selected=2 continuing={int(continuing)}"
        " eligible=3"]


class Members(unittest.TestCase):
    def test_distinguish_selected_sent_and_repeated(self):
        lines = ["EE-AI 30 p2 combat hit source=41 victim=123 owner=1 hp=16"]
        lines += response() + response(70, True)
        lines += ["EE-AI 75 p1 combat hit source=123 victim=41 owner=2 hp=20",
                  "EE-AI 76 p2 combat hit source=32 victim=123 owner=1 hp=21",
                  "EE-AI 77 p2 cp unit.death id=41 killer=1:arrow:s"]
        rosters, (a, b) = m.panels(lines, 2)
        self.assertEqual(len(rosters), 2)
        self.assertEqual(rosters[-1]["nearby_types"], "guard")
        self.assertEqual((a["orders"], a["death_ms"], a["killer"], a["landed"]), (2, 77, "1:arrow:s", 0))
        self.assertEqual((b["orders"], b["first_hit"], b["landed"], b["hp_taken"]), (1, 76, 1, 21))
        self.assertEqual(a["target_hits_after_first_order"], 1)
        self.assertEqual(m.panels(lines, 1), ([], []))

    def test_requires_complete_accurate_observer(self):
        for i, a, b in ((0, "ids=", "ids=1"), (1, "41,32", "41,51"), (3, "rank=2", "rank=1"),
                        (2, "unit=41", "unit=32"), (6, "target=123", "target=2"),
                        (3, "task=idle aim=-1", "task=attack aim=123")):
            lines = response()
            lines[i] = lines[i].replace(a, b)
            with self.assertRaises(ValueError):
                m.panels(lines, 2)
        for lines in (response()[1:], response()[:-1], response()[:4]+response()[5:],
                      response()[:3]+response(), ["EE-AI 42 p2 cp unit.death id=32"]+response()):
            with self.assertRaises(ValueError):
                m.panels(lines, 2)


if __name__ == "__main__":
    unittest.main()
