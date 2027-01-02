import unittest

import crossings


def report(*messages):
    def lines():
        yield "EE-GAME 0 p0 start seed=17"
        for event in messages:
            if event.startswith("EE-"):
                yield event
                continue
            time, command = event.split(" ", 1)
            yield f"EE-AI {time} p2 next next.print classic_lua {command} | f=52"
    return list(crossings.rows(lines()))


START = "150 army.cross id=7 start units=3 to=4,5"
AIR = "210 embark.air id=7 n=2 craft=1 sea=0 x=5 y=6"
ROSTER = "230 embark.roster id=7 at=1 ids=30,31"
END = "230 army.cross id=7 landed n=2 screen=0"
SAMPLE = "EE-GAME 300230 p2 sample epoch=11"


class Crossings(unittest.TestCase):
    def test_repeat_arrivals(self):
        first, second, third, other, failed = report(
            START, ROSTER, END, "240 army.swap id=7 old=30 new=40 type=cannon",
            "250 army.cross id=7 start units=2 to=4,5",
            "260 embark.roster id=7 at=1 ids=40,31",
            "260 army.cross id=7 landed n=2",
            "270 army.cross id=7 start units=2 to=4,5",
            "280 embark.roster id=7 at=1 ids=40,32",
            "280 army.cross id=7 landed n=2",
            "290 army.cross id=7 start units=2 to=9,9",
            "300 army.cross id=7 landed n=2",
            "310 army.cross id=7 start units=2 to=9,9", SAMPLE)
        self.assertEqual([r["visit"] for r in (first, second, third, other, failed)], [1, 2, 3, 1, ""])
        self.assertEqual([r["new_arrivals"] for r in (first, second, third, other, failed)], [2, 0, 1, "", ""])
        self.assertEqual(second["landed"], 2)

    def test_visit_follows_arrival_order_for_reinforcements(self):
        one, two = report(
            START, "160 army.cross id=8 start units=1 to=4,5",
            "190 embark.roster id=8 at=1 ids=31", "190 army.cross id=8 landed n=1",
            ROSTER, END, SAMPLE)
        self.assertEqual([one["visit"], two["visit"]], [1, 1])
        self.assertEqual([one["new_arrivals"], two["new_arrivals"]], [1, 1])

    def test_equipment_when_the_wave_landed(self):
        row, = report(
            "110 army.march id=7 at=1 ids=30:inf04_phalanx,31:gun_spear06_balistae,32:gun_siege04_catapult",
            START, AIR, "225 army.swap id=7 old=30 new=40 type=gun_siege06_trebuchet",
            "230 embark.roster id=7 at=1 ids=40,31", END,
            "240 army.swap id=7 old=31 new=41 type=gun_siege06_trebuchet",
            "EE-AI 260 p2 cp unit.death id=40 killer=1:b_guard_tower_middle:t",
            "EE-AI 270 p2 cp unit.death id=30 killer=1:b_guard_tower_middle:t",
            "EE-AI 280 p2 cp unit.death id=41 killer=1:inf04_phalanx:s", SAMPLE)
        self.assertEqual((row["guns_landed"], row["untyped"]), (1, 0))
        self.assertEqual((row["lost_300"], row["tower_losses_300"]), (2, 1))

    def test_separate_unknown_classes_and_short_observation(self):
        row, = report("110 army.march id=7 at=1 ids=30:inf04_phalanx",
                      START, AIR, ROSTER, END,
                      "EE-AI 300 p2 cp unit.death id=31 killer=1:b_guard_tower_bronze:t")
        self.assertEqual((row["guns_landed"], row["untyped"], row["tower_losses_300"]), (0, 1, ""))
        row, = report(START, AIR, END, SAMPLE)
        self.assertEqual((row["guns_landed"], row["untyped"], row["tower_losses_300"]), ("", "", ""))

    def test_charge_the_people_who_arrived(self):
        row, = report(
            START, "180 embark.join id=7 from=9 n=6", "200 embark.patrol id=7 flight=sweep",
            "210 embark.air id=7 n=2 craft=1 sea=4 x=5 y=6",
            "210 army.cross id=7 board ships=2 units=4 screen=0",
            "230 embark.roster id=7 at=1 ids=30", "230 embark.roster id=7 at=2 ids=31", END,
            "250 army.swap id=7 old=30 new=40 type=cannon",
            "260 army.swap id=7 old=40 new=50 type=paladin",
            "EE-AI 280 p1 cp building.lost id=1 built=1 last=50",
            "EE-AI 281 p1 cp building.lost id=2 built=0 last=50",
            "EE-AI 282 p1 cp unit.death id=3 last=31",
            "EE-AI 300 p2 cp unit.death id=32 last=0",
            "EE-AI 60230 p2 cp unit.death id=50 last=7",
            "EE-AI 60231 p2 cp unit.death id=31 last=8", SAMPLE)
        self.assertEqual((row["seed"], row["group"], row["route"]), ("17", "7", "mixed"))
        self.assertEqual((row["air_units"], row["sea_units"], row["landed"]), (2, 4, 2))
        self.assertEqual((row["joined"], row["patrols"], row["roster"]), (3, 1, "arrived"))
        self.assertEqual((row["lost_60"], row["lost_300"]), (1, 2))
        self.assertEqual((row["units_300"], row["buildings_300"]), (1, 1))

    def test_incomplete_data(self):
        row, = report(START, AIR, ROSTER)
        self.assertEqual((row["result"], row["roster"], row["lost_60"]), ("open", "", ""))
        row, = report(START, AIR, ROSTER, END, "EE-GAME 62000 p2 sample epoch=11")
        self.assertEqual((row["route"], row["lost_60"], row["lost_300"]), ("air", 0, ""))
        row, = report(START, AIR, END, SAMPLE)
        self.assertEqual((row["landed"], row["roster"], row["lost_60"]), (2, "", ""))
        with self.assertRaises(ValueError):
            report(START, AIR, "230 embark.roster id=7 at=1 ids=30,30", END)
        with self.assertRaises(ValueError):
            report(START, AIR, "230 embark.roster id=7 at=2 ids=31", END)

    def test_confirmed_losses_on_a_short_recording(self):
        partial = (START, AIR, ROSTER, END,
                   "EE-AI 231 p1 cp unit.death id=30 unit=enemy",
                   "EE-AI 500 p2 cp unit.death id=30 unit=tank killer=1:thor:s",
                   "EE-AI 510 p2 cp unit.death id=30 unit=tank killer=1:thor:s")
        first, = report(*partial)
        self.assertEqual((first["observed_lost"], first["wiped_ms"], first["lost_60"]), (1, "", ""))
        complete, = report(*partial, "EE-AI 725 p2 cp unit.death id=31 unit=marine killer=1:thor:s")
        self.assertEqual((complete["observed_lost"], complete["wiped_ms"]), (2, 495))
        self.assertEqual((complete["killers"], complete["casualties"]), ("2*thor", "1*tank 1*marine"))
        self.assertEqual((complete["lost_60"], complete["lost_300"]), ("", ""))
        later, = report(*partial, "EE-AI 301000 p2 cp unit.death id=31 unit=marine", SAMPLE)
        self.assertEqual((later["observed_lost"], later["wiped_ms"], later["lost_300"]), (1, "", 1))

    def test_reinforcements_close_the_old_crossing(self):
        main, other = report(START, START.replace("id=7", "id=9"),
            "180 embark.join id=7 from=9 n=5 added=3", "190 embark.guns id=7 began=0 added=1 ids=87",
            AIR, ROSTER, END, SAMPLE)
        self.assertEqual((main["joined"], main["guns_added"]), (3, 1))
        self.assertEqual((other["result"], other["end_ms"], other["roster"]), ("joined", 180, ""))

    def test_use_old_march_only_for_a_complete_party(self):
        march = "100 army.march id=7 n=2 at=1 ids=30:a,31:b"
        row, = report(march, START.replace("units=3","units=2"), AIR, END, SAMPLE)
        self.assertEqual((row["roster"], row["lost_300"]), ("march", 0))
        row, = report(march, START, AIR, END, SAMPLE)
        self.assertEqual((row["roster"], row["lost_300"]), ("", ""))

    def test_no_credit_for_a_return_or_an_open_trip(self):
        a,b,c = report(START, "175 army.cross id=7 board ships=1 units=3 screen=0",
                       "200 army.cross id=7 back why=home", "260 army.cross id=7 returned n=3",
                       "275 army.cross id=7 end=home", "305 army.cross id=7 start units=11 to=5,6",
                       "390 army.cross id=7 end=blockade", "500 army.cross id=9 start units=8 to=5,6")
        self.assertEqual((a["route"], a["recall"], a["result"], a["landed"]), ("sea", "home", "returned", 0))
        self.assertEqual((b["result"], b["route"], c["result"]), ("blockade", "", "open"))
