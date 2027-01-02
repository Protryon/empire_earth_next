"""Print the naval matchups in Classic's unit data as CSV."""
import csv
from pathlib import Path
import re
import sys

DB = Path(__file__).resolve().parents[2] / "data/db"
TARGETS = ("ship", "battleship", "ship_galley", "submarine", "aircraft_carrier",
           "building", "towers", "walls", "aa_building", "tower_space_turret",
           "aircraft", "bomber", "aircraft_carrier_fighter", "citizen")


def read(path):
    with path.open() as stream:
        yield from csv.DictReader(row for row in stream if not row.startswith("#"))


def matchups(db=DB):
    """Use the attacker's ammunition index in the target family's row."""
    families = {row["id"]: row for row in read(db / "dbfamily.csv")}
    tech = {row["mUnitClass"]: row for row in read(db / "dbtechtree.csv") if row["mMakesUnit"] == "1"}
    for u in sorted(read(db / "dbobjects.csv"), key=lambda r: r["id"]):
        name = u["id"]
        if not re.match(r"s\d\d_|a_carrier|b_guard_tower_|b_aa\d\d_|b_space_turret$", name) and name not in (
                "x07_golden_hind", "x09_agincourt_battleship"):
            continue
        order = tech.get(name)
        row = dict(unit=name, family=u["mFamily"], ammo=u["mAmmoType"], attack=int(u["mAttack"]),
                   reload_s=float(u["mReloadTime"]), range=float(u["mRange"]), hp=int(u["mHitPoints"]),
                   sight=float(u["mLineOfSight"]), tech=order["mID"] if order else "",
                   order=order["label"] if order else "",
                   obsolete_default=order["mObsoletedByDefault"] if order else "")
        for n, key in enumerate(("food", "wood", "stone", "gold", "iron"), start=2):
            row[key] = int(order[f"mCost{n}"]) if order else ""
        # Some hulls only carry other units. A nonzero ammunition-table
        # entry alone does not give them an attack.
        for target in TARGETS:
            percent = int(families[target][f"mDamage[{row['ammo']}]"])
            row[target + "_pct"] = percent
            row[target + "_dps"] = (round(row["attack"] * percent / (100 * row["reload_s"]), 3)
                                    if row["reload_s"] > 0 else 0)
        yield row


if __name__ == "__main__":
    rows = list(matchups())
    writer = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
