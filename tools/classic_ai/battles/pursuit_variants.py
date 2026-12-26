"""Rebuild the alternate orders for the Classic siege pursuit study."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contact_orders as orders


def variants(panel):
    yield from ("nearCrew", "waitCrew", "escort", "actual", "artillery", "soldier",
                "ranged", "careFire", "nearFocus", "waitFocus", "batteryFocus", "bowFocus")
    if panel in ("pilot", "later"):
        yield from ("guard", "focus", "damage", "tether")


def change(source, old, new):
    if source.count(old) != 1:
        raise ValueError("use groups.lua from the pursuit study and its original control")
    return source.replace(old, new)


def until(source, start, stop, replacement=""):
    first = source.index(start)
    last = source.index(stop, first)
    return change(source, source[first:last], replacement)


def alternatives(base, rally):
    """Separate the pursuit limit, fallback march, rally and ranged preferences."""
    focus_rule = 'if g.focus or (weapon and ranged and c.kind == "soldier") then'
    if focus_rule in rally:
        rally = change(rally, focus_rule, "if g.focus then")
    hold = until(rally, "            if limited then\n", "        end\n      end\n    end\n    for _, tid",
                 "            if limited then waiting = true end\n")
    hold = until(hold, "    if fighting > 0 and waiting and ", "    return fighting, land")
    for label, source in (("near", rally), ("wait", hold)):
        yield label+"Crew", source
        yield label+"Focus", change(source, "if g.focus then", focus_rule)
    for label, condition in (("batteryFocus", "weapon[u.type]"), ("bowFocus", "not weapon[u.type]")):
        rule = focus_rule.replace("ranged and", f"ranged and {condition} and")
        yield label, change(rally, "if g.focus then", rule)

    escort = until(hold, "        -- The fallback walk includes shooters.", "            -- A fleet can fire",
                   "        if others then\n")
    for piece in ("    local waiting\n", "        local limited = false\n",
                  "                    limited = not g.tether\n",
                  "            if limited then waiting = true end\n"):
        escort = change(escort, piece, "")
    escort = change(escort, "if limited and g.tethered", "if not g.tether and g.tethered")
    escort = change(escort, "return fighting, land, waiting", "return fighting, land")
    escort = change(escort, "local fighting, land, waiting =", "local fighting, land =")
    eligible = "(g.tether or not weapon[u.type])"
    yield "escort", escort
    yield "careFire", change(escort, "if g.focus then",
                             'if g.focus or (g.task == "attack" and c.kind == "soldier" and ranged) then')
    yield "artillery", change(escort, eligible, "(g.tether or weapon[u.type])")
    yield "guard", change(escort, eligible, '(g.tether or c.kind == "soldier" and not weapon[u.type])')
    both = change(escort, "local tether, tx, ty, weapon =", "local tether, tx, ty =")
    both = change(both, "y // guns, weapon end", "y // guns end")
    yield "soldier", change(both, eligible, '(g.tether or c.kind == "soldier")')
    yield "actual", change(both, eligible+"\n                        and ", "")

    focus = "                    if g.focus then"
    for label, extra in (("focus", ""), ("ranged", " and ranged")):
        rule = f'if g.focus or (g.task == "attack" and c.kind == "soldier"{extra}) then'
        yield label, change(base, focus, " "*20+rule)
    yield "damage", change(base, focus, """                    if g.task == "attack" and c.kind == "soldier" then
                        local key = u.type .. ">" .. c.u.type
                        local factor = hurts[key]
                        if factor == nil then
                            factor = ai.damage(u.type, c.u.type)
                            hurts[key] = factor
                        end
                        s = s - math.min(40, math.max(-40, (factor-100)//2))
                    end
""" + focus)
    center = "    g.cx, g.cy, g.strength = cx, cy, str\n"
    yield "tether", change(base, center, center+"""    if g.task == "attack" then
        g.tether, g.tether_x, g.tether_y = 6, cx, cy
    end
""")


def review(bank, scripts, directory):
    """Read each control once. Check both its army manifest and the replayed encounters."""
    for part in ("pilot", "later", "wall", "paired"):
        entries = orders.panel(part, directory)
        control = bank/(part+"_base")
        original = orders.source(control, orders.schedule(entries, False))
        baseline = orders.scout.score.score(control, quiet=True)
        for arm in variants(part):
            trial = bank/(part+"_"+arm)
            manifest = orders.source(trial, orders.schedule(entries, True), scripts/(arm+".lua"))
            if original != manifest:
                raise ValueError("different simulators, scripts or maps")
            scores = orders.scout.score.score(trial, quiet=True)
            for row in orders.compare(entries, baseline, scores):
                yield dict(panel=part, policy=arm, **row)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("control", type=Path)
    p.add_argument("rally", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--review", type=Path, help="directory with the completed battle panels")
    p.add_argument("--data", type=Path, default=Path("docs/Ai/results"))
    args = p.parse_args()
    scripts = dict(alternatives(args.control.read_text(), args.rally.read_text()))
    args.output.mkdir()
    for label, text in scripts.items():
        (args.output/(label+".lua")).write_text(text)
    if args.review:
        rows = list(review(args.review, args.output, args.data))
        orders.scout.score.csv_file(args.output/"battles.csv", rows)


if __name__ == "__main__":
    main()
