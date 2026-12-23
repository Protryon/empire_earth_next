"""Check when an attack at sea changed a land worker's first recall."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import militia_decisions
import sim_oracle
import territory_rows
import window_pairs
import worker_orders


def recalls(lines, seat, end, *, observed=True):
    moves, zones, parts = {}, [], []
    move = pending = None
    for ms, verb, body in metal_crews.events(lines, seat, end):
        if pending:
            if (verb != "next.print" or not body.startswith("classic_lua militia.zone ")
                    or pending[0] != ms):
                raise ValueError(f"missing naval danger zone at {pending[0]}")
            zone, hit = game_log.kv(body), pending[1]
            if (zone["source"] != "naval" or zone["at"] != hit["at"] or
                    int(zone["flee"]) != (4 if int(hit["close"]) else 8)):
                raise ValueError(f"inconsistent naval danger zone at {ms}")
            zones.append((ms, hit))
            pending = None
        elif verb == "next.print" and body.startswith("classic_lua coast.hit "):
            if not observed:
                raise ValueError("unexpected observer in a full game")
            pending = ms, game_log.kv(body)
        elif not observed and verb == "next.print" and body.startswith("classic_lua militia.zone "):
            zone = game_log.kv(body)
            if zone["source"] == "naval":
                if zone["flee"] not in ("4", "8"):
                    raise ValueError(f"unexpected naval radius at {ms}")
                zones.append((ms, dict(victim="unknown", close="1" if zone["flee"] == "4" else "0")))
        elif verb == "next.members" and body.startswith("move "):
            d = game_log.kv(body)
            parts.append((ms, "move", d["ids"], tuple(map(int, d["units"].split(",")))))
        elif verb == "next.cmd":
            move = (ms, game_log.kv(body), parts) if body.startswith("move ") else None
            parts = []
        elif verb == "next.print" and body.startswith("classic_lua flee "):
            if not move or ms != move[0] or ms in moves:
                raise ValueError(f"missing or duplicate recall at {ms}")
            _, receipt, ids = move
            if receipt["result"] != "ok" or int(receipt["n"]) != int(game_log.kv(body)["n"]):
                raise ValueError(f"unconfirmed recall at {ms}")
            if receipt["n"] == "1":
                members = [int(receipt["first"])]
            else:
                members = worker_orders.selection(ids, ms, "move", receipt)
            moves[ms] = set(members)
            move = None
    if pending:
        raise ValueError("incomplete naval observation")
    return moves, zones


def first_omitted(before, after, zones, kinds):
    """The first changed order must release workers and be near a relevant naval hit in time."""
    for ms in sorted(before.keys() | after.keys()):
        old, new = before.get(ms, set()), after.get(ms, set())
        if old == new:
            continue
        hits = [(t, d) for t, d in zones if 0 <= ms - t <= 31_100 and d["victim"] in kinds and d["close"] == "0"]
        if not new < old or not hits:
            raise ValueError(f"unexplained first recall at {ms}")
        return ms, old - new, len(hits)
    return None, set(), 0


def compare(watch, trial):
    seed, seat = window_pairs.check(watch, trial, ["militia.lua"])
    cfg, _, start, stop = arrivals.source(watch)
    end = min(stop, arrivals.source(trial)[3])
    actual = territory_rows.control_folder(cfg)
    trace = (watch / "ticks").read_bytes()
    if not trace or not (actual / "ticks").read_bytes().startswith(trace):
        raise ValueError(f"altered observer on {seed}")
    a, b = [sim_oracle.tick_lines(folder / "ticks") for folder in (watch, trial)]
    for folder, ticks in ((watch, a), (trial, b)):
        if not ticks or sim_oracle.tick_gap(folder / "ticks", ticks) or int(ticks[-1][1]["ms"]) < end - 1000:
            raise ValueError(f"incomplete tick trace on {seed}")
    change = next((int(y[1]["ms"]) for x, y in zip(a, b) if x != y and int(y[1]["ms"]) <= end), None)
    return track(watch, trial, seed, seat, start, end, change, observed=True)


def from_start(positions, old, new):
    """Use the paired score for the common cutoff and the first changed tick."""
    seen = set()
    with positions.open(newline="") as source:
        for r in csv.DictReader(source):
            if r["policy"] == "control":
                continue
            seed, seat = int(r["seed"]), int(r["seat"])
            if seed in seen or r["policy"] != new.name or seat not in (1, 2):
                raise ValueError(f"inconsistent pair on {seed}")
            seen.add(seed)
            change = int(r["first_changed_tick_ms"]) if r["first_changed_tick_ms"] else None
            yield track(old / str(seed), new / str(seed), seed, seat, 0, int(r["last_sample_ms"]),
                        change, observed=False)


def track(watch, trial, seed, seat, start, end, change, *, observed):
    moves, zones = recalls(game_log.path_lines(watch / "game.log"), seat, end, observed=observed)
    other, _ = recalls(game_log.path_lines(trial / "game.log"), seat, end)
    kinds = {"boat", "ship"} if trial.parent.name == "coastguard" else {"boat"}
    if not observed:
        kinds = {"unknown"}
    ms, roster, close = first_omitted(moves, other, zones, kinds)
    if (change is None) != (ms is None) or (change is not None and not 0 <= change-ms <= 1000):
        raise ValueError(f"first changed tick does not match recall on {seed}")
    counts = Counter(z["victim"] for _, z in zones if z["close"] == "0")
    cutoff = min(end, ms + 60_000) if ms else None
    until = min(end, ms + 600_000) if ms else None
    row = dict(seed=seed, seat=seat, policy=trial.parent.name, start_ms=start, end_ms=end, naval=len(zones),
               boats=counts["boat"], ships=counts["ship"], citizens=counts["citizen"],
               recalls=len(moves), selections=sum(map(len, moves.values())), new_recalls=len(other),
               new_selections=sum(map(len, other.values())), first_ms=ms, first_change=change,
               recent_hits=close, spared=len(roster), observed_ms=cutoff-ms if ms else None,
               follow_ms=until-ms if ms else None)
    if not observed:
        # The regular log identifies the zone and radius, not the victim.
        row["boats"] = row["ships"] = row["citizens"] = None
    for role, folder in (("old", watch), ("new", trial)):
        deaths = deliveries = later = lost = None
        if ms:
            log = folder / "game.log"
            lines = [line for line in game_log.path_lines(log) if line.startswith("EE-AI ")
                     and ms <= int(line.split(maxsplit=2)[1]) <= until]
            deaths, _ = militia_decisions.follow(lines, seat, ms, cutoff, roster)
            deliveries = militia_decisions.nearby_results(lines, seat, ms, cutoff, roster)["crew_deposits"]
            lost, _ = militia_decisions.follow(lines, seat, ms, until, roster)
            later = militia_decisions.nearby_results(lines, seat, ms, until, roster)["crew_deposits"]
        row[role + "_deaths"] = deaths
        row[role + "_deposits"] = deliveries
        row[role + "_deaths_10m"] = lost
        row[role + "_deposits_10m"] = later
    return row


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    source = p.add_mutually_exclusive_group(required=True)
    source.add_argument("--group", type=Path, nargs="+", action="append",
                        help="observer followed by one or more replay folders")
    source.add_argument("--direct", type=Path, nargs=3, metavar=("POSITIONS", "CONTROL", "TRIAL"))
    args = p.parse_args()
    if args.group and any(len(g) < 2 for g in args.group):
        p.error("each group requires both an observer and a trial")
    rows = list(from_start(*args.direct)) if args.direct else [compare(w, t) for w, *others in args.group for t in others]
    if not rows or len(rows) != len({(r["seed"], r["seat"], r["policy"]) for r in rows}):
        p.error("missing or duplicate comparisons")
    window_pairs.write(sys.stdout, rows)
