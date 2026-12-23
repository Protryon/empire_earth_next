"""Screen unselected Classic coasts and follow all affected openings across Copper rolls."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_launch as launch
import copper_openings as opening
import copper_panel as panel
import copper_scores as audit


MODULES = ("spears.lua", "econ.lua")
WAITS = {"passage": 90_000, "late": 180_000}


def opening_check(g, prior):
    """Require all earlier decisions and ticks, including the inactive parts of a coast."""
    if g.offset or g.seconds != 9000:
        raise ValueError("extend only an offset-zero opening to 150 minutes")
    first = prior / g.path.parent.name / str(g.seed)
    _, ticks, events = audit.extension_rows.check_prefix(first, g.path)
    return dict(screen_ticks=ticks, screen_events=events)


def identical_pilot(root, seed):
    groups, _ = opening.load_openings(seed, {v: (root, MODULES) for v in ("depart", "passage")}, [0])
    old, new = [groups[name][0] for name in ("depart", "passage")]
    audit.check_replay(old, new.path)
    return dict(seed=seed, seat=new.seat, ticks=old.path.joinpath("ticks").read_bytes().count(b"\n"),
                events=sum(1 for _ in audit.extension_rows.events(old.path)))


def check_clock(policy, data):
    if not data:
        return
    delay = data["berth_ms"] - data["since"]
    if not WAITS[policy] <= delay < WAITS[policy] + 15_000:
        raise ValueError("departure outside scheduled window")
    if data["back_ms"] and data["back_ms"] < data["since"] + WAITS[policy] + 15_000:
        raise ValueError("assignment interrupted the launch")


def score(root, seed, offsets, short, prior, policy="passage", *, inactive=False):
    variants = {"home": (root, ()), policy: (root, MODULES)}
    groups, _ = opening.load_openings(seed, variants, offsets)
    base = groups["home"]
    first = groups[policy][0]
    planned = launch.departure(list(audit.LOG.path_lines(first.path/"game.log")), first.seat, active=True)
    if not short and not planned and not inactive:
        raise ValueError("follow-up requested on an inactive coast")
    end = min(max(g.game[2][g.seat]) for arm in groups.values() for g in arm.values())
    for arm in groups.values():
        for i, g in arm.items():
            if g.seconds != (4500 if short else 9000):
                raise ValueError("unexpected duration")
            row = launch.score_game(g, base[i], end, planned)
            if prior and i == 0:
                row.update(opening_check(g, prior))
            if not planned and row["order_ms"] is not None:
                raise ValueError("a passive launch check changed commands")
            if planned and g is not base[i]:
                check_clock(policy, row)
            yield row


def screen(parts, policy="passage", *, opposite=False):
    """Check paired opening evidence and retain all inactive maps in the incidence report."""
    games = {}
    for row in parts:
        key = int(row["seed"])
        arm = row["policy"]
        p = games.setdefault(key, {})
        seat = 1 + key % 4 // 2
        if (arm in p or arm not in ("home", policy) or int(row["offset"])
                or int(row["seat"]) != (3 - seat if opposite else seat)):
            raise ValueError(f"duplicate or unexpected opening on {key}")
        p[arm] = row
    if not games:
        raise ValueError("empty screen")
    for seed, pair in sorted(games.items()):
        if set(pair) != {"home", policy}:
            raise ValueError("missing opening")
        a, b = pair["home"], pair[policy]
        if (a["sample_ms"] != b["sample_ms"] or a.get("berth_ms", "") != b.get("berth_ms", "")
                or a.get("order_ms") or (b.get("order_ms") or "") != (b.get("berth_ms") or "")):
            raise ValueError(f"unexpected decision or sample on {seed}")
        if not b.get("order_ms") and any(a[k] != b[k] for k in ("end_ms", "result", "fish_45", "food_60")):
            raise ValueError("inactive opening failed to replay")
        yield a
        yield b


def main():
    p = argparse.ArgumentParser(description=__doc__)
    cli = p.add_subparsers(dest="mode", required=True)
    join = cli.add_parser("join")
    join.add_argument("output", type=Path)
    join.add_argument("parts", type=Path, nargs="+")
    join.add_argument("--policy", choices=WAITS, default="passage")
    join.add_argument("--opposite", action="store_true", help="require the other seat on every map")
    for key in ("verify", "screen", "full"):
        sub = cli.add_parser(key)
        sub.add_argument("root", type=Path)
        sub.add_argument("seeds", type=int, nargs="+")
        if key != "verify":
            sub.add_argument("--policy", choices=WAITS, default="passage")
        if key == "full":
            sub.add_argument("--prior", type=Path)
            sub.add_argument("--zero", action="store_true", help="check a targeted opening, including no change")
            sub.add_argument("--all-caps", action="store_true", help="extend even when both games timed out")
            mode = sub.add_mutually_exclusive_group()
            mode.add_argument("--longer", type=Path)
            mode.add_argument("--plan", action="store_true")
    args = p.parse_args()
    if args.mode == "join":
        rows = list(screen(panel.stats.read(args.parts), args.policy, opposite=args.opposite))
        panel.write(args.output, rows)
        for r in rows:
            if r["policy"] == args.policy and r["order_ms"]:
                print(r["seed"], r["seat"])
        return
    if len(set(args.seeds)) != len(args.seeds):
        p.error("expected distinct maps")
    if args.mode == "verify":
        rows = [identical_pilot(args.root, n) for n in args.seeds]
        out = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
        out.writeheader()
        out.writerows(rows)
        return
    short = args.mode == "screen"
    zero = getattr(args, "zero", False)
    data = [r for n in args.seeds
            for r in score(args.root, n, [0] if short or zero else [0, 1, 5, 10], short,
                           getattr(args, "prior", None), args.policy, inactive=zero)]
    opening.output(data, dict.fromkeys(("home", args.policy), args.root),
                   plan=getattr(args, "plan", False), longer=getattr(args, "longer", None),
                   all_caps=getattr(args, "all_caps", False))


if __name__ == "__main__":
    main()
