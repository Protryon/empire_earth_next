"""Change the destination of a Classic push after a wall falls. Measure time to the barracks."""
import argparse
from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contact_orders as orders
from battery_rescue import SIEGE

s = orders.scout.s
score = orders.scout.score
LIVE = "1f5c1c21607e458915113a6ceb88a0b8e29833ef43ef381e0afbd167f03849c3"
ARMIES = ((12, 2), (30, 4), (40, 6))
TURN = """local original = M.battery
function M.battery(g, recs, view)
    g.task, g.role, g.cover_max = "push", "push", 0
    local h = g.opening
    if h and not g.turned and view.time - h.at >= 12000 then
        local dx, dy = h.gx-h.x, h.gy-h.y
        if math.abs(dx) >= math.abs(dy) then
            g.x, g.y = h.gx, h.gy + (dx > 0 and 5 or -5)
        else
            g.x, g.y = h.gx - (dy > 0 and 5 or -5), h.gy
        end
        g.turned, g.way_t, g.path, g.place_t = true, 0, nil, view.time
        print(string.format("gap.turn at=%d,%d from=%d,%d goal=%d,%d", h.x,h.y,h.gx,h.gy,g.x,g.y))
    end
    local result, x, y = original(g, recs, view)
    if h and g.turned and not g.reused and h == g.opening and h.axis and same_goal(g,h) then
        g.reused = true
        print("gap.reused axis=" .. h.axis)
    end
    return result, x, y
end

return M
"""


def small():
    for seat in (1, 2):
        for guards in ((s.TOWER,), (s.PIKE,)*4):
            for n, g in ARMIES:
                yield dict(era=3, guard="tower" if guards == (s.TOWER,) else "infantry"), s.Battle(
                    f"gap{n}d{len(guards)}", 4027, (s.PIKE,)*n+(s.GUN,)*g, (s.WALL,)*11+(s.BARRACKS,)+guards,
                    seat=seat, gap=16, width=10, start_epoch=3, order="pilot")


def forts():
    for seed in (2459, 3187):
        ages = ((s.PIKE, s.GUN, s.JAVELIN, s.LANCER), (s.PIKEMAN, s.TREBUCHET, s.LONGBOW, s.KNIGHT))
        for era, (foot, gun, bow, horse) in enumerate(ages):
            tower, wall = s.TOWERS[era], s.WALLS[era]
            guards = [(tower,), (foot,)*4, (tower,)*2+(bow,)*4+(foot,)*4, (tower,)+(horse,)*6]
            for seat in (1, 2):
                for i, guard in enumerate(guards):
                    for n, g in ARMIES:
                        yield dict(era=3+2*era, guard=("tower", "infantry", "mixed", "mounted")[i]), s.Battle(
                            f"gap{era}-{n}-{i}", seed, (foot,)*n+(gun,)*g, (wall,)*11+(s.BARRACKS,)+guard,
                            seat=seat, gap=16, width=10, start_epoch=3+2*era, order="pilot",
                            response="hunt" if i == 3 else "defend")


def reverse():
    """Approach from the other side on fresh layouts, after fixing the near-side case."""
    for meta, battle in forts():
        if meta["guard"] == "infantry" or battle.attack.count(s.GUN)+battle.attack.count(s.TREBUCHET) == 2:
            continue
        yield meta, replace(battle, facing=-1, seed={2459: 4862, 3187: 3901}[battle.seed])


PANELS = dict(small=small, forts=forts, reverse=reverse)


def script(controller, expected):
    if sha256(controller).hexdigest() != expected or not controller.endswith(b"return M\n"):
        raise ValueError("wrong siege controller")
    return controller.removesuffix(b"return M\n") + TURN.encode()


def events(path):
    prefix = "debugstring EE-AI "
    with path.open() as f:
        return [line.removeprefix(prefix).rstrip() for line in f
                if line.startswith(prefix) and line[len(prefix):].split()[0].isdecimal()]


def change(left, right):
    """Every simulation hash and order through the new destination must agree."""
    turns = [[i for i, line in enumerate(lines) if " next.print gap.turn " in line] for lines in (left, right)]
    if turns[0] != turns[1] or len(turns[0]) > 1:
        raise ValueError("different destination changes")
    stop = turns[0][0]+1 if turns[0] else None
    if left[:stop] != right[:stop]:
        raise ValueError("different history before changing buildings")
    if any(" next.print gap.reused " in line for line in left):
        raise ValueError("unexpected reuse in control")
    times = [int(line.split()[0]) for line in right if " next.print gap.reused " in line]
    at = int(left[stop-1].split()[0]) if stop else None
    if len(times) > 1 or (times and (not at or times[0] < at)):
        raise ValueError("invalid reuse event")
    return dict(turn_ms=at, reuse_ms=times[0] if times else None,
                passages=sum(" fort.passage " in line for line in left),
                new_passages=sum(" fort.passage " in line for line in right))


def report(folder, panel, controllers):
    entries = list(PANELS[panel]())
    games = [b for _, b in entries]
    roots, scores, settings = [], [], []
    for name, code in controllers.items():
        root, source = folder/(name+"-"+panel), folder/(name+".lua")
        if source.read_bytes() != code:
            raise ValueError("unexpected destination change or controller")
        settings.append(orders.source(root, games, source))
        roots.append(root)
    if settings[0] != settings[1]:
        raise ValueError("different armies, scripts or simulator")
    for root in roots:
        scores.append(score.score(root, quiet=True))
    for i, (row, a, b) in enumerate(zip(orders.compare(entries, *scores), *scores, strict=True)):
        left, right = (events(root/f"{i:05}"/"trace") for root in roots)
        timing = change(left, right)
        if a["breach_ms"] != b["breach_ms"] or a["initial"] != b["initial"]:
            raise ValueError("different first breach or deployment")
        yield dict(**row, **timing, breach_ms=a["breach_ms"], rear_ms=a["rear_ms"], new_rear_ms=b["rear_ms"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("old", type=Path)
    parser.add_argument("new", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--score", choices=PANELS)
    args = parser.parse_args()
    controllers = dict(home=script(args.old.read_bytes(), SIEGE), live=script(args.new.read_bytes(), LIVE))
    if args.score:
        rows = list(report(args.folder, args.score, controllers))
        score.csv_file(args.folder/(args.score+".csv"), rows)
    else:
        args.folder.mkdir(parents=True, exist_ok=True)
        for name, code in controllers.items():
            with (args.folder/(name+".lua")).open("xb") as f:
                f.write(code)
        for panel, build in PANELS.items():
            (args.folder/(panel+".json")).write_text(json.dumps([b.record() for _, b in build()]))


if __name__ == "__main__":
    main()
