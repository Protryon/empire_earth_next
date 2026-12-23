"""Check Classic raid withdrawals against verified checkpoints and the original roster."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import raid_parties
import sim_oracle
import territory_rows
import window_pairs
import worker_orders


def shares(d):
    t = {key: int(d[key]) for key in ("own", "front", "enemy", "buildings", "close", "near", "busy", "engaged", "home")}
    if not (t["enemy"]*2 > t["own"]*3 and 0 <= t["front"] <= t["own"]
            and 0 <= t["close"] <= t["buildings"] <= t["enemy"]
            and 0 <= t["engaged"] <= t["busy"] <= t["near"] and t["home"] in (0, 1)):
        raise ValueError("inconsistent strength observation")
    # Equality is insufficient for a retreat. Measure which decisions
    # could change before trying a different order.
    out = {k: int(2*t["enemy"] <= 3*(t["own"]+t[k])) for k in ("near", "busy", "engaged")}
    soldiers = t["enemy"]-t["buildings"]
    return dict(**t, local_turn=out["near"], fighting_turn=out["busy"], same_turn=out["engaged"],
                building_turn=int(2*soldiers <= 3*t["own"]), distant_turn=int(2*(soldiers+t["close"]) <= 3*t["own"]))


def pressures(folder, history):
    cfg, seed, _, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    baseline = territory_rows.control_folder(cfg)
    ticks = (folder / "ticks").read_bytes()
    if not ticks or not (baseline / "ticks").read_bytes().startswith(ticks):
        raise ValueError(f"observer changed play on {seed}")
    for line in game_log.path_lines(folder / "game.log"):
        if " group.pressure " not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or int(m[1]) > end or m[4] != "next.print":
            continue
        d = game_log.kv(m[5])
        r = history[str(seed), str(seat), d["id"]]
        if (int(r["at_ms"])+int(r["flee_ms"]) != int(m[1])
                or r["own"] != d["own"] or r["foe"] != d["enemy"]):
            raise ValueError(f"withdrawal did not reproduce on {seed} at {m[1]}")
        yield dict(seed=seed, seat=seat, group=d["id"], ms=m[1], at=d["at"], **shares(d),
                   after_lost=r["after_lost"], after_killed=r["after_killed"],
                   after_lost_value=r["after_lost_value"], after_killed_value=r["after_killed_value"])


def initial_roster(records, seat, party):
    ids = []
    for line in records:
        if " party.sent " not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or int(m[1]) != party["at_ms"] or m[4] != "next.print":
            continue
        d = game_log.kv(m[5])
        if d["id"] == str(party["group"]):
            ids.extend(d["members"].split(","))
    if len(set(ids)) != party["members"] or len(ids) != party["members"]:
        raise ValueError("incomplete initial roster")
    return tuple(ids)


def first(folder):
    cfg, seed, _, end = arrivals.source(folder)
    seat = cfg["candidate_seat"]
    base = territory_rows.control_folder(cfg)
    a, b = [sim_oracle.tick_lines(d / "ticks") for d in (base, folder)]
    if not b or not a or any(int(t[-1][1]["ms"]) < end-1000 for t in (a, b)):
        raise ValueError(f"partial logs on {seed}")
    changed = next((int(y[1]["ms"]) for x, y in zip(a, b) if x != y and int(y[1]["ms"]) <= end), None)
    first_party = None
    rows = []
    for label, path in (("control", base), (folder.parent.name, folder)):
        records = list(game_log.path_lines(path / "game.log"))
        party = next(raid_parties.measure(records, seat, end, returns=True), None)
        if not party or party["why"] == "cutoff":
            raise ValueError(f"missing or incomplete raid in {path}")
        key = tuple(party[k] for k in ("at_ms", "group", "phase", "sent", "members"))
        key += (initial_roster(records, seat, party),)
        if first_party is not None and key != first_party:
            raise ValueError(f"first deployment differs on {seed}")
        first_party = key
        rows.append(dict(seed=seed, seat=seat, policy=label, trial=folder.parent.name, end_ms=end, changed_ms=changed,
                         **party))
    if changed and changed < first_party[0]:
        raise ValueError(f"changed before dispatch on {seed}")
    return rows


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--history", type=Path, help="link observer traces to the full Pre games")
    p.add_argument("folder", type=Path, nargs="+")
    args = p.parse_args()
    if args.history:
        with args.history.open(newline="") as f:
            history = {(r["seed"], r["seat"], r["group"]): r for r in csv.DictReader(f)}
        rows = [r for folder in args.folder for r in pressures(folder, history)]
    else:
        rows = [r for folder in args.folder for r in first(folder)]
    key = lambda r: (r["seed"], r["seat"], r["group"], r.get("trial"), r.get("policy"))
    if not rows or len({key(r) for r in rows}) != len(rows):
        p.error("missing or duplicate observations")
    window_pairs.write(sys.stdout, rows)
