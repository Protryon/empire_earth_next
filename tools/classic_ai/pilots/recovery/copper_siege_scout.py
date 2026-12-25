"""Count available guards and reinforcements at the first mounted response to artillery."""
import argparse
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_siege_relief as relief

escort, log = relief.cf.escort, relief.log
duel = escort.duel


def first(lines, seat):
    tag = f" p{seat} next next.print classic_lua siege.respond "
    for line in lines:
        if tag in line:
            d = log.kv(line)
            if int(d["cavalry"]) and d["type"].startswith("gun_"):
                return int(line.split()[1]), d["target"]
    return None


def check(folder, base, info, seat, seed, tags):
    rec = json.loads((folder/"branch.json").read_text())
    if (rec["save"] != info["save"] or rec["at_ms"] != info["at_ms"] or rec["seat"] != seat
            or rec["seed"] != seed or rec["end_ms"] != duel.copper.read_result(folder)["game_ms"]):
        raise ValueError("different saved game or missing coverage")
    if tags:
        escort.verify_scripts(info, rec, seat, folder/"scripts", militia=True)
    elif info["scripts"] != duel.pair.fingerprint(folder/"scripts"):
        raise ValueError("different control scripts")
    ticks = duel.copper.compare(base, folder, allow_drift=True, trial_end_ms=rec["end_ms"])
    if type(ticks) is not int or ticks != rec["comparison"]:
        raise ValueError("observer changed the game")
    emitted, ordinary = [], []
    prefix = f" p{seat} next next.print classic_lua siege."
    for line in log.path_lines(folder/"game.log"):
        _, sep, after = line.partition(prefix)
        if sep and after.split()[0] in tags:
            emitted.append(line)
        else:
            ordinary.append(line)
    return emitted, ordinary, ticks


def snapshot(eyes, offers, at, target):
    def on_time(lines):
        return [line for line in lines if int(line.split()[1]) == at]

    view, = [log.kv(line) for line in on_time(eyes)]
    budget, *chunks = on_time(offers)
    data = log.kv(budget)
    choices = [entry.split(":") for line in chunks for entry in log.kv(line)["units"].split(",")]
    if int(data["count"]) != len(choices) or data["target"] != target or not data["type"].startswith("gun_"):
        raise ValueError("wrong target or truncated class list")
    local = Counter()
    for name, status, total, idle, land, close, reach in choices:
        if not 0 <= int(close) <= int(land) <= int(idle) <= int(total) or status not in ("0","1","2","3"):
            raise ValueError("invalid local offer")
        if int(close):
            local[status] += 1
    return {k:int(view[k]) for k in ("enemy","guns","guard","riders","home","free","melee","idle")} | dict(
        target=target, weapon=data["type"], troops=int(data["troops"]), reserve=int(data["share"]),
        retry_ms=int(data["retry"]), unavailable=local["0"], blocked=local["1"], allowed=local["2"], unknown=local["3"])


def audit(banks, root):
    for seat, bank in enumerate(banks, 1):
        for report in sorted(bank.glob("rnghome??/*/report.json")):
            base, seed = report.parent, int(report.parent.name)
            offset = int(base.parent.name[-2:])
            at, target = first(log.path_lines(base/"game.log"), seat)
            request = (at//1000-75)*1000
            info = json.loads((base/f"resume-{request}/verified.json").read_text())
            saved = base/f"checkpoint-{request}.sav"
            if not request <= info["at_ms"] < request+1000 or info["save"] != duel.copper.digest(saved):
                raise ValueError("wrong checkpoint")
            d = root / str(request)
            _, plain, ticks = check(d/"control", base, info, seat, seed, ())
            eyes, a, a_ticks = check(d/"rideSight", base, info, seat, seed, ("eyes",))
            offers, b, b_ticks = check(d/"ridePay", base, info, seat, seed, ("budget","offers"))
            if (plain != a or a != b or first(plain, seat) != (at,target) or not ticks == a_ticks == b_ticks):
                raise ValueError("decision log changed during observation")
            yield dict(seed=seed, seat=seat, offset=offset, request_ms=request, response_ms=at,
                       ticks=ticks) | snapshot(eyes, offers, at, target)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("banks", type=Path, nargs=2, help="seat banks with the selected checkpoint replays")
    p.add_argument("observations", type=Path, help="REQUEST_MS/{control,rideSight,ridePay}")
    p.add_argument("output", type=Path)
    args = p.parse_args()
    rows = list(audit(args.banks, args.observations))
    if not rows:
        p.error("empty checkpoint bank")
    relief.cf.panel.write(args.output, rows)
    print(len(rows), "verified observations")


if __name__ == "__main__":
    main()
