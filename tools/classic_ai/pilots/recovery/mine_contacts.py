"""Verify each local step in a full game and follow the first contact common to both openings."""
import argparse
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import playtest_economy as economy

panel = economy.cf.panel
WINDOW = 30_000


def xy(s):
    x, y = map(int, s.split(","))
    return x, y


def dist(a, b):
    return sum((x-y)**2 for x, y in zip(a, b, strict=True))


def read(lines, seat, end, *, towers=False):
    hits, losses, orders, steps = [], {}, defaultdict(list), []
    last, last_hit, start = None, {}, {}
    for line in lines:
        event = economy.orders.EVENT.match(line)
        if not event or int(event[1]) > end:
            continue
        t, who = map(int, event.group(1, 2))
        group, verb, body = event.group(3, 4, 5)
        if verb not in ("hit", "next.death", "next.cmd", "next.print"):
            continue
        if verb == "next.print" and not body.startswith("classic_lua militia.step "):
            continue
        fields = dict(v.split("=", 1) for v in body.partition(" |")[0].split() if "=" in v)
        if group == "combat" and verb == "hit":
            if who > 0 and who != int(fields["owner"]):
                if int(fields["owner"]) == seat:
                    last_hit[int(fields["victim"])] = t
                hits.append((t, who, int(fields["source"]), int(fields["victim"]),
                             (int(fields["x"]), int(fields["y"]))))
        elif who != seat:
            continue
        elif verb == "next.death" and fields["unit"] == "citizen" and not economy.log.off_map_citizen(line):
            killer = int(fields["killer"].split(":")[0])
            if killer > 0 and killer != seat:
                i = int(fields["id"])
                if i in losses:
                    raise ValueError("repeated citizen death")
                losses[i] = t, (int(fields["x"]), int(fields["y"]))
        elif verb == "next.cmd":
            last = t, body.split()[0], fields
            if last[1] == "gather" and fields["result"] == "ok" and fields["n"] == "1":
                orders[int(fields["first"])].append((t, int(fields["a"])))
        elif verb == "next.print":
            u, guard, mine = (int(fields[k]) for k in ("worker", "guard", "mine"))
            before, after, site = (xy(fields[k]) for k in ("from", "to", "site"))
            if not (last and last[:2] == (t, "move") and
                    all(last[2][k] == str(v) for k, v in dict(n=1, result="ok", first=u, a=after[0], b=after[1]).items())):
                raise ValueError("missing accepted one-worker move")
            if not (0 < dist(before, after) <= 4 and max(dist(z, site) for z in (before, after)) <= 9):
                raise ValueError("step out of bounds")
            if guard <= 0 or guard == u or dist(xy(fields["at"]), site) > 81:
                raise ValueError("invalid guard")
            elapsed = int(fields["elapsed"])
            if not elapsed:
                if u not in last_hit or not 0 <= t-last_hit[u] <= 1100:
                    raise ValueError("no recent hit on this miner")
                start[u] = t
            if not 0 <= elapsed < 15000 or start.get(u) != t-elapsed:
                raise ValueError("step outside the delay window")
            if not orders[u] or orders[u][-1][1] != mine:
                raise ValueError("step away from the assigned site")
            last = None
            # Verify the full sequence even if we only report the steps
            # taken with a friendly tower as the nearest available cover.
            if not towers or fields.get("cover") == "tower":
                steps.append((t, u, guard, mine, site))
    return hits, losses, orders, steps


def first_worker(data, end, seat):
    """One observation per miner, even if the same unit took several steps."""
    hits, losses, orders, steps = data
    notes, counted = Counter(), set()
    for at, worker, guard, mine, site in steps:
        if worker in counted:
            continue
        counted.add(worker)
        if at+WINDOW > end:
            notes["incomplete"] += 1
            continue
        stop = at + WINDOW
        notes["observed"] += 1
        death = losses.get(worker, (stop+1,))[0]
        if death < at:
            raise ValueError("dead miner received a move")
        notes["lost"] += death <= stop
        notes["return_orders"] += any(at < t <= stop and order == mine for t, order in orders[worker])
        guard_hit = next((t for t, player, source, _, pos in hits if at <= t <= stop
                          and player == seat and source == guard and dist(pos, site) <= 36), None)
        notes["guard_contact"] += guard_hit is not None
        notes["help_alive"] += guard_hit is not None and guard_hit < death
        notes["help_then_lost"] += guard_hit is not None and guard_hit < death <= stop
        # Count exposed miners, not unique nearby losses. A single
        # coworker death can overlap several individual windows.
        notes["other_loss_nearby"] += any(i != worker and at < t <= stop and dist(pos, site) <= 36
                                         for i, (t, pos) in losses.items())
    return dict(steps=len(steps), miners=len(counted), **{k: notes[k] for k in
                ("incomplete", "observed", "lost", "return_orders", "guard_contact",
                 "help_alive", "help_then_lost", "other_loss_nearby")})


def follow(data, step, seat):
    """Hits alone cannot establish continuous pursuit. Leave unobserved switches blank."""
    hits, losses, orders, _ = data
    start, worker, guard, mine, site = step
    trigger = [h for h in hits if start-1100 <= h[0] <= start and h[1] != seat and h[3] == worker]
    if not trigger or trigger != sorted(trigger, key=lambda h: h[0]):
        raise ValueError("missing attack at the decision")
    at = trigger[-1][0]
    opponents = {h[2] for h in trigger if h[0] == at}
    stop = start + WINDOW
    enemy = [(t, victim) for t, _, a, victim, _ in hits if start < t <= stop and a in opponents]
    switch = next((t-start for t, target in enemy if target != worker), None)
    assist = next((t-start for t, player, a, _, pos in hits
                   if start <= t <= stop and player == seat and a == guard and dist(pos, site) <= 36), None)
    death = losses.get(worker, (stop+1,))[0]
    return trigger, dict(worker=worker, mine=mine, guard=guard, attackers=len(opponents), hit_ms=at,
                         life_ms=min(WINDOW, death-start), lost=int(death <= stop),
                         guard_contact_ms=assist, next_other_ms=switch,
                         further_hits=sum(target == worker for _, target in enemy),
                         same_mine=int(any(start < t <= stop and i == mine for t, i in orders[worker])),
                         nearby_lost=sum(i != worker and start < t <= stop and dist(site, pos) <= 36
                                         for i, (t, pos) in losses.items()))


def matched(rows, roots, *, towers=False):
    observed, pairs = [], []
    it = iter(rows)
    seen = set()
    control = "earlyChase" if towers else "steadyLabor"
    for a, b in zip(it, it, strict=True):
        key = tuple(a[k] for k in ("seed", "seat", "offset"))
        if (key in seen or a["order_ms"] or a["policy"] != control or a["policy"] == b["policy"]
                or any(a[k] != b[k] for k in ("seed", "seat", "offset", "sample_ms"))):
            raise ValueError("inconsistent mine comparison")
        seen.add(key)
        seat, end = int(a["seat"]), int(a["sample_ms"])
        runs = []
        for row in (a, b):
            path = panel.folder_for(roots[0], row, roots[1]) / "game.log"
            data = read(economy.log.path_lines(path), seat, end, towers=towers)
            if len(data[1]) != int(row["land_combat_deaths"]):
                raise ValueError("combat log disagrees with the score")
            runs.append(data)
        trial = runs[1]
        stamp = int(b["order_ms"] or end+1)
        if runs[0][-1] or (trial[-1][0][0] if trial[-1] else end+1) != min(stamp, end+1):
            raise ValueError("the first order change must be a mine step")
        info = dict(zip(("seed", "seat", "offset"), key))
        observed.append(info | dict(policy=b["policy"], sample_ms=end) | first_worker(trial, end, seat))
        if stamp + WINDOW > end:
            continue
        contact = None
        for row, run in zip((a, b), runs):
            hits, result = follow(run, trial[-1][0], seat)
            if contact and contact != hits:
                raise ValueError("different attackers before the decision")
            contact = hits
            pairs.append(info | dict(policy=row["policy"], order_ms=stamp) | result)
    return observed, pairs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", nargs=2, type=Path)
    p.add_argument("input", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--towers", action="store_true", help="compare tower cover with mobile guards alone")
    args = p.parse_args()
    with args.input.open(newline="") as f:
        observed, pairs = matched(csv.DictReader(f), args.root, towers=args.towers)
    panel.write(args.output, observed)
    panel.write(args.output.with_suffix(".first.csv"), pairs, ("seed", "seat", "offset", "policy", "order_ms"))
    print(len(observed), "games and", len(pairs)//2, "matched first contacts")


if __name__ == "__main__":
    main()
