"""Track the same riders from the first changed order in each verified flank game."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march
import copper_siege_relief as town


def launches(lines, seat):
    """The receipt follows a group of individual orders to the same tile."""
    moves = []
    for line in lines:
        e = town.EVENT.match(line)
        if not e or int(e[2]) != seat:
            continue
        ms, verb, body = int(e[1]), e[4], e[5].partition(" |")[0]
        if verb == "next.cmd" and body.startswith("move "):
            d = town.log.kv(body)
            if d["n"] == "1" and d["result"] == "ok":
                moves.append((ms, d["a"], d["b"], d["first"], body))
                continue
        if verb == "next.print" and body.startswith("classic_lua siege.form "):
            fields = town.log.kv(body)
            sent, enemy, guard = (int(fields[k]) for k in ("sent", "enemy", "guard"))
            orders = moves[-sent:]
            if (not 1 <= sent <= 6 or len(orders) != sent or len({m[:3] for m in orders}) != 1 or
                    orders[0][0] != ms or len({m[3] for m in orders}) != sent or
                    enemy < 1 or guard < sent):
                raise ValueError("flank formation without matching accepted moves")
            yield ms, enemy, guard, {m[3]: "rider" for m in orders}, orders[0][4]
        moves.clear()


def guns(lines, seat, team, start, end):
    """Only destruction is directly observable for every enemy weapon."""
    dead = {}
    for ms, side, verb, _, d in march.escort.events(lines, end):
        if (ms >= start and side == 3-seat and verb in ("unit.death", "next.death")
                and d["unit"] in march.GUNS):
            if d["id"] in dead:
                raise ValueError("duplicate gun death")
            dead[d["id"]] = (ms-start, d.get("last") in team)
    return dict(guns_lost=len(dead), by_riders=sum(last for _, last in dead.values()),
                first_gun_ms=min((t for t, _ in dead.values()), default=None))


def compare(roots, games, horizons):
    if not games or not horizons or min(horizons) < 1 or len(set(horizons)) != len(horizons):
        raise ValueError("need games and distinct positive horizons")
    prices, seen = town.exchange.prices(), set()
    for a, b in zip(games[::2], games[1::2], strict=True):
        keys = ("seed", "seat", "offset", "sample_ms")
        key = seed, seat, offset, end = tuple(int(a[k]) for k in keys)
        if (key[:3] in seen or any(a[k] != b[k] for k in keys) or seat not in (1, 2) or
                a["policy"] == b["policy"] or min(int(a["end_ms"]), int(b["end_ms"])) < end):
            raise ValueError("mismatched pair")
        seen.add(key[:3])

        def read(game):
            folder = roots[seat-1]/f"rng{game['policy']}{offset:02}"/str(seed)
            return list(town.log.path_lines(folder/"game.log"))

        control, trial = read(a), read(b)
        flights = list(launches(trial, seat))
        if any(launches(control, seat)):
            raise ValueError("formation in reference game")
        if not flights and not b["order_ms"]:
            continue
        if not flights or str(flights[0][0]) != b["order_ms"] or flights[0][-1] != b["changed"]:
            raise ValueError("first changed order was not the recorded flank")
        # Later groups come from diverged histories and can no longer be paired by ID.
        start, enemy, guard, team, _ = flights[0]
        for seconds in horizons:
            stop = min(start + 1000*seconds, end+1)
            for game, lines in ((a, control), (b, trial)):
                crew = march.fight(lines, seat, team, start, stop, prices)
                # No particular enemy weapon has been seen at launch.
                area = town.observe(lines, seat, town.Order(start, -1, -2, 0, 0), stop, prices)
                yield dict(seed=seed, seat=seat, offset=offset, policy=game["policy"], start_ms=start,
                           seconds=seconds, observed_ms=stop-start, enemy=enemy, guard=guard, riders=len(team),
                           launches=len(flights) if game is b else 0,
                           **{"crew_"+k: crew[k] for k in ("shooters", "dead", "first_hit_ms", "dealt", "taken",
                                                            "lost", "killed", "exchange")},
                           **guns(lines, seat, team, start, stop),
                           **{k: area[k] for k in ("citizens", "enemy_citizens", "towers", "buildings",
                                                  "incoming", "military", "enemy_military", "exchange")})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path, nargs=2)
    parser.add_argument("pairs", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--seconds", type=int, nargs="+", default=[60, 180, 300])
    args = parser.parse_args()
    with args.pairs.open(newline="") as stream:
        games = list(csv.DictReader(stream))
    rows = list(compare(args.roots, games, args.seconds))
    if rows:
        town.cf.panel.write(args.output, rows)
    print(len(rows)//(2*len(args.seconds)), "first flanks in", len(games)//2, "pairs")


if __name__ == "__main__":
    main()
