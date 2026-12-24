"""Find large Classic evacuations and check passive replays of the available destinations."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_exit_cohorts as exits
import copper_raid_sides as survey

OFFSETS = (0, 1, 5, 10)
COUNTS = ("remote", "toward", "keep", "far", "field", "danger", "close", "guard")


def orders(lines, seat):
    """All targeted withdrawals from at least five enemies, including small selections."""
    for row in exits.checked(lines, seat):
        if row["nearby"] is None or row["raiders"] <= 4 or not row["pulled"]:
            continue
        if row["result"] != "ok" or not row.get("identified") or len(set(row["workers"])) != row["pulled"]:
            raise ValueError(f"unverified roster at {row['ms']}")
        yield row


def select(bank, seeds, mirrored):
    """Keep every draw in a seat when any draw has a qualifying order. Never use the outcome."""
    if len(set(seeds)) != len(seeds):
        raise ValueError("duplicate seed")
    for seat in (1, 2):
        root = Path(f"{bank}{seat}") if mirrored else bank
        for seed in seeds:
            if not mirrored and 1+seed%4//2 != seat:
                continue
            counts = {}
            for offset in OFFSETS:
                folder = root/f"rngcheckmine{offset:02d}"/str(seed)
                cfg = json.loads((folder/"config.json").read_text())
                if cfg["seeds"] != [seed] or cfg.get("candidate_seat", 1) != seat or cfg["seconds"] != 9000:
                    raise ValueError(f"unexpected game {folder}")
                seen = orders(exits.log.path_lines(folder/"game.log"), seat)
                counts[offset] = sum(o["pulled"] >= 20 for o in seen)
            for offset, n in counts.items():
                yield dict(seed=seed, seat=seat, offset=offset, opportunities=n, keep=int(any(counts.values())))


def decisions(lines, seat):
    for line in lines:
        if " next.print classic_lua militia.route " not in line or f" p{seat} " not in line:
            continue
        tag = exits.log.kv(line)
        data = {k: int(tag[k]) for k in COUNTS}
        if (tag["kind"] not in ("town", "tower", "fallback") or int(tag["count"]) <= 0
                or min(data.values()) < 0 or data["remote"] > 1 or data["toward"] > 1):
            raise ValueError("invalid route counts")
        if data["remote"]:
            reason = "outpost"
        elif tag["kind"] == "tower":
            reason = "tower"
        elif not data["toward"]:
            reason = "direction"
        else:
            reason = "alternative" if data["keep"] else "no_drop"
        if reason not in ("alternative", "no_drop") and any(data[k] for k in COUNTS[2:]):
            raise ValueError("unrequested destination search")
        yield dict(ms=int(line.split()[1]), count=int(tag["count"]), kind=tag["kind"], reason=reason, **data)


def inspect(bank, seed, seat, offset, expected):
    folders = [bank/f"rng{tag}{offset:02d}"/str(seed) for tag in ("checkmine", "roadwatch")]
    record = survey.verify(*folders, seat, labels=("route",))
    lines = list(exits.log.path_lines(folders[1]/"game.log"))
    killed = {int(d[1]): d[0] for d in exits.casualties.deaths(lines, seat, record["end_ms"])}
    identity = dict(seed=seed, seat=seat, offset=offset)
    rows = []
    for move, info in zip(orders(lines, seat), decisions(lines, seat), strict=True):
        ms = move["ms"]
        if ms != info["ms"] or move["pulled"] != info["count"]:
            raise ValueError(f"mismatched withdrawal {identity} at {ms}")
        rows.append(identity | info | dict(raiders=move["raiders"], soldiers=move["soldiers"],
                                           complete=int(ms+120_000 <= record["end_ms"]),
                                           deaths=sum(ms < killed.get(uid, 0) <= ms+120_000
                                                      for uid in move["workers"])))
    if sum(r["count"] >= 20 for r in rows) != expected:
        raise ValueError("wrong number of large groups")
    return identity | record | dict(orders=len(rows), large=expected), rows


def probe(bank, eligibility):
    checks, rows = [], []
    seen = set()
    for event in eligibility:
        seed, seat, offset, count = (int(event[k]) for k in ("seed", "seat", "offset", "opportunities"))
        if (seed, seat, offset) in seen or count < 0 or offset not in OFFSETS or seat not in (1, 2):
            raise ValueError("duplicate or invalid case")
        seen.add((seed, seat, offset))
        if count:
            verified, moves = inspect(bank, seed, seat, offset, count)
            checks.append(verified)
            rows.extend(moves)
    return checks, rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="mode", required=True)
    pick = commands.add_parser("select")
    pick.add_argument("bank", type=Path)
    pick.add_argument("out", type=Path)
    pick.add_argument("seeds", type=int, nargs="+")
    pick.add_argument("--mirrored", action="store_true")
    replay = commands.add_parser("probe")
    replay.add_argument("bank", type=Path)
    replay.add_argument("counts", type=Path)
    replay.add_argument("folder", type=Path)
    args = parser.parse_args()
    if args.mode == "select":
        exits.panel.write(args.out, list(select(args.bank, args.seeds, args.mirrored)))
    else:
        checks, rows = probe(args.bank, exits.panel.stats.read([args.counts]))
        args.folder.mkdir(exist_ok=True, parents=True)
        exits.panel.write(args.folder/"probes.csv", checks)
        exits.panel.write(args.folder/"options.csv", rows)
        print(Counter(r["reason"] for r in rows if r["count"] >= 20))
