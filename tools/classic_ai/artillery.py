"""Ranged siege classes in lib.tactics. Only early weapons can enter the town arena."""
CATAPULT = "gun_siege04_catapult"
TREBUCHET = "gun_siege06_trebuchet"
BASILISK = "gun_siege07_basilisk_cannon"
BOMBARD = "gun_artillery08_bombard"
SERPENTINE = "gun_siege09_serpentine_cannon"
TO_INDUSTRIAL = (CATAPULT, TREBUCHET, BASILISK, BOMBARD, SERPENTINE)
GUNS = frozenset((*TO_INDUSTRIAL, "gun_siege10_howitzer_cannon", "gun_siege13_paladin_cannon",
                  "gun_artillery10_artillery", "gun_artillery13_colossus"))
