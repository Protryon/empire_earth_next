"""Check survivors' individual distances when a town attack reaches home."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import raid_parties
import territory_rows
import window_pairs
import worker_orders


def readings(lines, seat, end):
    records = {}
    for line in lines:
        if " classic_lua return." not in line:
            continue
        m = worker_orders.EVENT.match(line)
        if not m or int(m[2]) != seat or int(m[1]) > end or m[4] != "next.print":
            continue
        ms = int(m[1])
        msg = m[5].partition(" | ")[0]
        d = game_log.kv(msg)
        phase = msg.split()[1].removeprefix("return.")
        key = (ms, d["id"], phase)
        if key in records or phase not in ("start", "end"):
            raise ValueError(f"invalid home reading at {ms}")
        x, y = map(int, d["home"].split(","))
        if x < 0 or y < 0:
            raise ValueError("invalid rally point")
        n, near, town, away, low, missing, maxsq = (int(d[k]) for k in
                                                   ("n", "near", "town", "away", "low", "missing", "maxsq"))
        if (not 0 <= near <= town or min(missing, away, maxsq) < 0 or town + away + missing != n
                or not 0 <= low <= town + away or (maxsq > 625) != bool(away)
                or (maxsq > 144) != (town + away > near)):
            raise ValueError(f"inconsistent home counts at {ms}")
        records[key] = dict(home=d["home"], n=n, near=near, town=town, away=away,
                            low=low, missing=missing, maxsq=maxsq)
    return records


def join(parties, records):
    for p in parties:
        if not p["retreat"] or p["why"] != "home":
            continue
        at, group = p["at_ms"], p["group"]
        departure = at + p["flee_ms"]
        start = records[departure, group, "start"]
        final = records[at + p["duration_ms"], group, "end"]
        if start["home"] != final["home"] or start["n"] != p["alive"] or final["n"] != p["back"]:
            raise ValueError(f"unexpected return for {group} at {at}")
        yield dict(at_ms=at, group=group, recall_ms=departure, travel_ms=p["duration_ms"] - p["flee_ms"],
                   sent=p["sent"], alive=p["alive"], missing_at_order=start["missing"],
                   away_at_order=start["away"], low_at_order=start["low"],
                   after_lost=p["after_lost"], after_killed=p["after_killed"], **final)


def read(observer, trial=None):
    cfg, seed, _, end = arrivals.source(observer)
    seat = cfg["candidate_seat"]
    source = territory_rows.control_folder(cfg)
    if trial:
        window_pairs.check(trial, observer, ["army.lua"])
        if arrivals.source(trial)[1:] != arrivals.source(observer)[1:]:
            raise ValueError("different observation windows")
        source = trial
    elif observer.parent.name != "returnwatch":
        raise ValueError("supply the reference trial for changed routes")
    ticks = (observer / "ticks").read_bytes()
    expected = (source / "ticks").read_bytes()
    if not ticks or (ticks != expected if trial else not expected.startswith(ticks)):
        raise ValueError(f"position observer changed play on {seed}")
    log = observer / "game.log"
    records = readings(game_log.path_lines(log), seat, end)
    parties = raid_parties.measure(game_log.path_lines(log), seat, end, pushes=True, returns=True)
    result = list(join(parties, records))
    if not result:
        raise ValueError(f"no complete return on {seed}")
    for row in result:
        yield dict(seed=seed, seat=seat, policy=trial.parent.name if trial else "control",
                   start_ms=cfg["checkpoint"]["at_ms"], end_ms=end, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare", nargs=3, type=Path, action="append", required=True,
                        metavar=("OBSERVER_FOLDER", "TRIAL_FOLDER", "SEED"))
    args = parser.parse_args()
    reports = []
    for observed, base, name in args.compare:
        if not str(name).isdecimal():
            parser.error("expected a seed number")
        groups = [list(read(observed / "returnwatch" / name)),
                  list(read(observed / "legtrace" / name, base / "returnleg" / name)),
                  list(read(observed / "towntrace" / name, base / "returntown" / name))]
        first = {(r[0]["seed"], r[0]["seat"], r[0]["start_ms"], r[0]["at_ms"], r[0]["recall_ms"],
                  r[0]["home"], r[0]["sent"], r[0]["alive"], r[0]["missing_at_order"], r[0]["away_at_order"],
                  r[0]["low_at_order"]) for r in groups}
        if len(first) != 1 or groups[0][0]["seed"] != int(str(name)):
            raise ValueError(f"different first withdrawals on {name}")
        reports.extend(r[0] for r in groups)
    if len({(r["seed"], r["seat"], r["at_ms"], r["policy"]) for r in reports}) != len(reports):
        parser.error("duplicate observation")
    window_pairs.write(sys.stdout, reports)
