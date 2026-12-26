"""Compare early protection of the guns to the live response after a hit."""
import argparse
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cavalry_contacts as contacts
import wall_retarget

s = contacts.s
PILOTS = {
    "small": ("close", "wide", "two", "wait"),
    "light": ("wide", "field", "rider"),
    "paired": ("wide", "field"),
    "observed": ("field",),
    "large": ("field", "rider"),
}
EARLY = """-- Try to meet an approaching soldier before the first hit. Ignore
-- anything that cannot harm the weapon. Leave the others on their orders.
local function early(g, recs, cands, view)
    local gun, enemy, nearest
    for _, u in ipairs(recs) do
        if weapon[u.type] and not G.committed[u.id] then
            for _, c in ipairs(cands) do
                local t = c.u
                if c.kind == "soldier" and t.armed and t.player == g.target then
                    local dist = d2(u.x, u.y, t.x, t.y)
                    if dist <= 36 and (not nearest or dist < nearest)
                            and ai.can_hurt(t.type, u.type) then
                        gun, enemy, nearest = u, t, dist
                    end
                end
            end
        end
    end
    if not gun then return end
    intercept(recs, enemy, gun.x, gun.y)
end

"""


def scripts(source):
    """Rebuild the six variants from the same live post-breach controller."""
    if sha256(source).hexdigest() != wall_retarget.LIVE:
        raise ValueError("expected siege.lua from 80dd8bc83f")
    flag = "local function rescue("
    close = source.decode().replace(flag, EARLY + flag)
    close = close.replace("    if not g.line then rescue(g, recs, view) end", """    if not g.line then
        rescue(g, recs, view)
        if not g.rescue then early(g, recs, cands, view) end
    end""")
    wide = close.replace("dist <= 36", "dist <= 81")
    call = "    intercept(recs, enemy, gun.x, gun.y)"
    check = "    if #G.defences_near(enemy.x, enemy.y, 24, 1) > 0 then return end\n"
    field = wide.replace(call, check + call)
    definition = "local function intercept(recs, target, sx, sy)"
    two = wide.replace(definition, definition[:-1]+", limit)").replace("math.min(4, #troops)",
                                                                        "math.min(limit or 4, #troops)")
    two = two.replace(call, call[:-1]+", 2)")
    free = wide.replace(definition, definition[:-1]+", free)").replace(call, call[:-1]+", true)")
    hit = "and ai.can_hurt(u.type, target.type) then"
    free = free.replace(hit, 'and (not free or u.action ~= "attack") '+hit)
    hook = "local function early(g, recs, cands, view)"
    rider = field.replace(hook, "local mounted = {[14]=true, [15]=true, [19]=true, [41]=true}\n"+hook)
    hurt = "and ai.can_hurt(t.type, u.type) then"
    rider = rider.replace(hurt, "and mounted[ai.class(t.type).family] "+hurt)
    return dict(close=close, wide=wide, two=two, wait=free, field=field, rider=rider)


def observed(rows):
    """Use each column once. The attackers and formation gaps here are synthetic."""
    seen = set()
    for row in rows:
        if row["count"] != "0" or row["seconds"] != "300" or row["policy"] != "sightNow":
            continue
        seed, seat, group = (int(row[k]) for k in ("seed", "seat", "group"))
        key = seed, seat, group
        names = tuple(row["members"].split())
        enemy = row["attacker"]
        guns = sum(u in s.GUNS for u in names)
        if key in seen or seat not in (1, 2) or len(names) != int(row["units"]):
            raise ValueError("repeated or incomplete formation")
        if not guns or guns != int(row["guns"]) or enemy not in s.TROOPS or set(names) - set(s.TROOPS):
            raise ValueError("missing gun or unknown assailant")
        seen.add(key)
        for defenders in (2, 6):
            for side in (1, 2):
                for lag in (0, 10):
                    yield dict(seed=seed, seat=seat, group=group, threat=enemy, lag=lag), s.Battle(
                        f"gun{seed}_{group}_{defenders}_{lag}", 4283, names,
                        (s.BARRACKS,)+(enemy,)*defenders, seat=side, gap=16, width=10,
                        response="hunt", battery_lag=lag)
    if not seen:
        raise ValueError("no recorded columns")


def large():
    for era, (line, weapon, rider, shot) in enumerate(((s.PIKE, s.GUN, s.LANCER, s.JAVELIN),
                                                       (s.PIKEMAN, s.TREBUCHET, s.KNIGHT, s.LONGBOW))):
        for men, guns in ((30, 4), (40, 6)):
            for i, guard in enumerate(((rider,)*16, (rider,)*8+(line,)*6+(shot,)*8)):
                for side in (1, 2):
                    for lag in (0, 10):
                        yield dict(era=3+2*era, threat=("riders", "mixed")[i], lag=lag), s.Battle(
                            f"guard{era}_{men}_{i}_{lag}", 4493, (line,)*men+(weapon,)*guns,
                            (s.BARRACKS,)+guard, seat=side, gap=16, width=12, facing=-1,
                            start_epoch=3+2*era, response="hunt", battery_lag=lag)


def entries(panel, rosters):
    if panel == "observed":
        with rosters.open() as f:
            return list(observed(csv.DictReader(f)))
    if panel == "large":
        return list(large())
    if panel == "small":
        return [(m, b) for m, b in contacts.light() if b.seat == 1 and m["cover"] in (0, 1) and m["lag"] in (0, 10)]
    return list(contacts.PANELS[panel]())


def compare(folder, panel, cases, variants):
    results = []
    for name in PILOTS[panel]:
        path = folder/(name+".lua")
        if path.read_bytes() != variants[name].encode():
            raise ValueError(f"changed {name} controller")
        rows = contacts.orders.report(cases, folder/f"home-{panel}", folder/f"{name}-{panel}", path, order="pilot")
        if panel in ("small", "light", "paired"):
            contacts.check_sites(rows)
        results.extend(dict(policy=name, **row) for row in rows)
    return results


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("siege", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("--rosters", type=Path, default=Path("docs/Ai/results/classic_rescue_columns.csv"))
    p.add_argument("--score", type=Path, help="rescore the recorded runs into this directory")
    args = p.parse_args()
    variants = scripts(args.siege.read_bytes())
    if args.score is None:
        args.folder.mkdir(parents=True, exist_ok=True)
        for name, body in variants.items():
            (args.folder/(name+".lua")).write_text(body)
    else:
        args.score.mkdir(parents=True, exist_ok=True)
    for panel in PILOTS:
        cases = entries(panel, args.rosters)
        if args.score is not None:
            rows = compare(args.folder, panel, cases, variants)
            contacts.orders.scout.score.csv_file(args.score/f"classic_first_hit_{panel}.csv", rows)
        else:
            for trial in (False, True):
                label = panel if trial else "home-"+panel
                games = contacts.orders.schedule(cases, trial, order="pilot")
                (args.folder/(label+".json")).write_text(json.dumps([b.record() for b in games], indent=2)+"\n")


if __name__ == "__main__":
    main()
