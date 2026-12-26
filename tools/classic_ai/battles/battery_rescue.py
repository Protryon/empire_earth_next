"""Rebuild the Classic siege response scripts and rescore the matched cavalry engagements."""
import argparse
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cavalry_contacts as contacts

orders = contacts.orders
SIEGE = "05bff0d90a4988f27e2c765139de1cfc98ce35222b268d1293e9fa638bd36a74"
SIGHT = "13c899ccf77a0d4362b61d52b73c09b81b309435b2a36bbad41eb82a3035491f"


def scripts(siege, sight):
    """Start with the unmodified battery and the isolated live sight check."""
    if sha256(siege).hexdigest() != SIEGE or sha256(sight).hexdigest() != SIGHT:
        raise ValueError("expected the original siege and sight controllers")
    code, groups = siege.decode(), sight.decode()
    hook = "M.is_wall, M.defended, M.defences_near = is_wall, defended, defences_near"
    both = groups.replace(hook, hook+'\nrequire("lib.groups").defences_near = defences_near')
    variants = {
        "sightNow": both,
        "noRescue": code.replace("    if not g.line then rescue(g, recs, view) end",
                                 "    -- test the ordinary group orders alone"),
        "allNear": code.replace("math.min(4, #troops)", "#troops"),
    }
    start = code.index("    table.sort(troops,", code.index("local function intercept("))
    end = code.index("        if d ~= e then", start)
    key = """    local bonus = {}
    for _, u in ipairs(troops) do
        bonus[u.id] = ai.damage(u.type, target.type) or 0
    end
"""
    ready = """        local ar = d <= ((a.range or 0)//100+1)^2
        local br = e <= ((b.range or 0)//100+1)^2
        if ar ~= br then return ar end
"""
    priority = "        if bonus[a.id] ~= bonus[b.id] then return bonus[a.id] > bonus[b.id] end\n"
    factor = "ai.damage(u.type, target.type) or 0"
    strike = key.replace(factor, f"({factor}) * (u.attack or 0)")
    for name, setup, test in (("counter", key, ""), ("ready", key, ready), ("strike", strike, ready)):
        variants[name] = code[:start]+setup+code[start:end]+test+priority+code[end:]

    flag = "    if not help and not view.guard_hits then return end\n"
    multi = code.replace(flag, flag+"    local engaged = {}\n")
    target = 'if t and t.armed and t.category == "soldier" and t.player == g.target'
    multi = multi.replace(target, target.replace("if t and ", "if t and not engaged[t.id] and "))
    line = "                intercept(recs, t, u.x, u.y)\n"
    variants["split"] = multi.replace(line+"                return", line+"                engaged[t.id] = true")
    variants["pairs"] = variants["split"].replace("math.min(4, #troops)", "math.min(2, #troops)")
    test = "                and ai.can_hurt(u.type, target.type) then"
    close = "near(target.x, target.y, sx, sy, 4)"
    reach = "near(u.x, u.y, target.x, target.y, (u.range or 0)//100+2)"
    for name, rule in (("melee", close), ("stay", reach), ("ring", close+" and "+reach)):
        variants[name] = code.replace(test, "                and "+rule+"\n"+test)
    return {name: text.encode() for name, text in variants.items()}


def prepare(folder, variants):
    folder.mkdir(parents=True, exist_ok=True)
    for name, text in variants.items():
        with (folder/(name+".lua")).open("xb") as f:
            f.write(text)
    for name, panel in contacts.PANELS.items():
        cases = [replace(b, order="pilot").record() for _, b in panel()]
        (folder/(name+".json")).write_text(json.dumps(cases, indent=2)+"\n")
    groups = orders.schedule(list(contacts.light()), True)
    (folder/"groups.json").write_text(json.dumps([b.record() for b in groups], indent=2)+"\n")


def verify(panel, control, folder, variants):
    entries = list(contacts.PANELS[panel]())
    for name in (variants if panel == "light" else ("stay",)):
        source = folder/(name+".lua")
        if source.read_bytes() != variants[name]:
            raise ValueError(f"edited controller {source}")
        order = "groups" if name == "sightNow" else "pilot"
        rows = orders.report(entries, control, folder/(name+"-"+panel), source, order=order)
        if panel in ("paired", "light"):
            contacts.check_sites(rows)
        for row in rows:
            yield dict(panel=panel, policy=name, **row)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("siege", type=Path)
    p.add_argument("sight", type=Path)
    p.add_argument("folder", type=Path)
    p.add_argument("--score", choices=contacts.PANELS)
    p.add_argument("--control", type=Path)
    p.add_argument("--output", type=Path)
    args = p.parse_args()
    variants = scripts(args.siege.read_bytes(), args.sight.read_bytes())
    if args.score:
        if not (args.control and args.output):
            p.error("scoring needs --control and --output")
        rows = list(verify(args.score, args.control, args.folder, variants))
        orders.scout.score.csv_file(args.output, rows)
    elif args.control or args.output:
        p.error("specify a panel with --score")
    else:
        prepare(args.folder, variants)


if __name__ == "__main__":
    main()
