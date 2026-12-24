"""Follow a gate placement through the command log without a special observer build."""
import argparse
import csv
from math import hypot
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_fort as fort

play = fort.play


def sites(lines, seat, end, towers):
    """Only shots, confirmed kills and built losses can prove completion."""
    rows, posts = [], {}
    choice = None
    hits = play.WorkerHits()
    for line in lines:
        if not any(k in line for k in (" fort.face ", " next.cmd ", " combat hit ",
                                      " cp building.lost ", " cp unit.death ", " next next.death ", " build.start ")):
            continue
        event = play.pressure.EVENT.match(line)
        if not event:
            continue
        ms, owner, verb, body = int(event[1]), int(event[2]), event[4], event[5]
        if ms >= end:
            continue
        if owner != seat:
            if verb in ("unit.death", "next.death"):
                data = play.KV(body)
                source = data.get("last")
                if verb == "next.death":
                    # Worker deaths log the attacker's class but omit its ID.
                    # Match the hit to this victim in this tick before crediting a post.
                    if play.pressure.game_log.off_map_citizen(body):
                        continue
                    source = hits.source(ms, owner, data)
                p = posts.get(source)
                if p and data.get("killer", "").startswith(f"{seat}:b_guard_tower_"):
                    if p["built"] == 0:
                        raise ValueError("unfinished tower credited with a kill")
                    p["built"] = 1
                    p["kills"] += 1
                    if data["unit"] in play.pressure.CITIZENS:
                        p["citizens"] += 1
            continue
        if choice and (ms != choice["ms"] or (verb == "next.cmd" and not body.startswith("build "))):
            choice = None
        if verb == "next.print" and body.startswith("classic_lua fort.face "):
            d = play.KV(body)
            fort.direction(d)
            x, y = fort.xy(d["site"])
            gx, gy = fort.xy(d["gate"])
            choice = dict(ms=ms, gate=d["gate"], site=d["site"], home=d["home"], normal=d["normal"],
                          old=d["old"], distance=round(hypot(x-gx, y-gy), 3),
                          result="no order", tower=None, builder=None, id=None, start=None,
                          built=None, lost_ms=None, first_hit_ms=None, hits=0, damage=0, kills=0,
                          citizens=0, repairs=0, stone=None)
            rows.append(choice)
            stock = play.KV(body.partition(" | ")[2])
        elif choice and verb == "next.cmd":
            d = play.KV(body)
            name = towers.get(d["a"])
            if not name:
                raise ValueError("gate proposal followed by unrelated build")
            choice.update(result=d["result"], tower=name, builder=d["first"])
            if d["result"] == "ok":
                ident = d["b"]
                if int(ident) <= 0 or ident in posts:
                    raise ValueError("invalid tower id")
                paid = play.KV(body.partition(" | ")[2])
                if "s" in stock and "s" in paid:
                    choice["stone"] = int(stock["s"])-int(paid["s"])
                choice["id"] = ident
                posts[ident] = choice
            choice = None
        elif verb == "next.print" and body.startswith("classic_lua build.start "):
            if rows and rows[-1]["ms"] == ms and rows[-1]["id"] and not rows[-1]["start"]:
                if body.split()[2] != rows[-1]["tower"]:
                    raise ValueError("tower and building class differ")
                rows[-1]["start"] = 1
        elif verb == "next.cmd" and body.startswith("repair "):
            d = play.KV(body)
            if d["result"] == "ok" and d["a"] in posts:
                posts[d["a"]]["repairs"] += 1
        elif verb == "hit":
            d = play.KV(body)
            hits.hit(ms, d)
            p = posts.get(d["source"])
            if p:
                # A projectile can land after a completed tower falls.
                if p["built"] == 0:
                    raise ValueError("unfinished tower credited with a hit")
                if p["first_hit_ms"] is None:
                    p["first_hit_ms"] = ms
                p["built"] = 1
                p["hits"] += 1
                p["damage"] += int(d["hp"])
        elif verb == "building.lost":
            d = play.KV(body)
            p = posts.get(d["id"])
            if p:
                if (p["lost_ms"] is not None or not d["unit"].startswith("b_guard_tower_")
                        or p["site"] != f'{d["x"]},{d["y"]}' or (p["built"] and not int(d["built"]))):
                    raise ValueError("tower loss inconsistent with tower order")
                p.update(lost_ms=ms, built=int(d["built"]))
    return rows


def collect(folder, roots):
    objects = play.weapons.table(play.pressure.priority.exchange.TREE.with_name("dbobjects.csv"))
    towers = {d["row"]: name for name, d in objects.items() if name.startswith("b_guard_tower_")}
    seen, data = set(), []
    with (folder/"games.csv").open(newline="") as source:
        for game in csv.DictReader(source):
            if game["policy"] != "screenwall":
                continue
            seed, seat, offset, end = (int(game[k]) for k in ("seed", "seat", "offset", "sample_ms"))
            key = seed, seat, offset
            if key in seen or seat not in (1, 2) or end <= 0:
                raise ValueError("invalid gate game")
            seen.add(key)
            path = roots[seat-1]/f"rngscreenwall{offset:02d}"/str(seed)/"game.log"
            for p in sites(fort.audit.LOG.path_lines(path), seat, end, towers):
                data.append(dict(seed=seed, seat=seat, offset=offset, end_ms=end, **p))
    if not seen:
        raise ValueError("missing placement games")
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("panel", type=Path)
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    records = collect(args.panel, args.roots)
    fort.panel.write(args.out, records, ["seed", "seat", "offset"])
    print(len(records), "proposals,", sum(r["result"] == "ok" for r in records), "accepted")
