"""Match tree warnings to accepted orders and the job a citizen was doing when first hit."""
import argparse
from collections import defaultdict
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import metal_crews

log = metal_crews.game_log


def audit(events, start=0):
    """Read the full lead-in, even for a window starting partway through a game."""
    gather, jobs, dead, loss, hazards, offers = {}, {}, {}, {}, defaultdict(list), {}
    for ms, verb, body in events:
        if verb == "next.cmd" and body.startswith(("gather ", "build ", "repair ", "wall ", "garrison ")):
            d = log.kv(body)
            if d.get("result") != "ok" or d["n"] != "1":
                continue
            uid = d["first"]
            if body.startswith("gather "):
                gather[uid] = ms, d["a"]
                jobs.pop(uid, None)
            elif uid in gather:
                jobs.setdefault(uid, (ms, body.split()[0]))
        elif verb == "next.death" and body.startswith("unit=citizen ") and not log.off_map_citizen(body):
            d = log.kv(body)
            uid = d["id"]
            if uid in dead:
                raise ValueError(f"duplicate death of citizen {uid}")
            dead[uid] = ms, d
        elif verb == "next.print" and body.startswith("classic_lua cutters.offer "):
            d = log.kv(body)
            if d["dest"] == "0":
                offers[ms, d["worker"]] = d["tree"]
        elif verb == "next.print" and body.startswith("classic_lua cutters.loss "):
            d = log.kv(body)
            uid, tree = d["worker"], d["tree"]
            if uid in loss or int(d["order"]) > ms:
                raise ValueError("duplicate or premature tree warning")
            loss[uid] = ms, int(d["order"]), tree, int(d["until_ms"])
            hazards[tree].append((ms, int(d["until_ms"])))

    for uid in dict.fromkeys((*dead, *loss)):
        when, death = dead.get(uid, (None, {}))
        warning, order, site, until = loss.get(uid, (None, None, None, None))
        if warning is None and death.get("doing") != "wood":
            continue
        trip, tree = gather.get(uid, (None, None))
        if warning is not None and (order, site) != (trip, tree):
            raise ValueError(f"warning for {uid} does not match a recorded gather order")
        if (when if when is not None else warning) < start:
            continue
        switched, job = jobs.get(uid, (None, ""))
        if when is not None and ((trip is not None and trip > when) or (switched is not None and switched > when)):
            raise ValueError("order after death")
        elapsed = int(death.get("hit", -1))
        first = when - elapsed if elapsed >= 0 else None
        prior = any(t < trip < expiry for t, expiry in hazards[tree]) if trip is not None else False
        yield dict(worker=uid, tree=tree, order_ms=trip, reassigned_ms=switched, job=job,
                   hit_ms=first, before_hit=int(first is not None and switched is not None and switched < first),
                   death_ms=when, doing=death.get("doing"), now=death.get("now"), killer=death.get("killer"),
                   warning_ms=warning, avoid_until=until, warned_at_dispatch=int(prior),
                   failed_search=int(tree is not None and offers.get((trip, uid)) == tree))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path, help="complete game log with command receipts")
    parser.add_argument("--seat", type=int, required=True)
    parser.add_argument("--start-ms", type=int, default=0)
    parser.add_argument("--end-ms", type=int, default=2**31-1)
    args = parser.parse_args()
    if args.seat <= 0 or not 0 <= args.start_ms < args.end_ms:
        parser.error("need a player and an increasing time interval")
    rows = list(audit(metal_crews.events(log.path_lines(args.game), args.seat, args.end_ms), args.start_ms))
    if not rows:
        parser.error("no reported cutter losses")
    out = csv.DictWriter(sys.stdout, fieldnames=list(rows[0]), lineterminator="\n")
    out.writeheader()
    out.writerows(rows)


if __name__ == "__main__":
    main()
