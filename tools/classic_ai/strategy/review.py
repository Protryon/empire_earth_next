"""Build single-decision Classic alternatives and link blind observations to matched game branches."""
import argparse
import csv
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import jev
import screen


def overlay(army, choice):
    if choice not in jev.CHOICES:
        raise ValueError("unknown strategy")
    code = (HERE / "review.lua").read_text().replace('local requested = "classic"', f'local requested = "{choice}"')
    start = "local function push_step(view, memory)"
    hook = "    local ids, own = push_candidates(view, a)"
    if army.count(start) != 1 or army.count(hook) != 1:
        raise ValueError("Classic changed, check the decision point")
    return army.replace(start, code + "\n" + start).replace(hook,
        hook + "\n    if review(view, a, e, bx, by, ids, own) then return end")


def prepare(out):
    army = (screen.pair.AI / "classic_lua/army.lua").read_text()
    for choice in jev.CHOICES:
        dest = out / choice / "classic_lua"
        dest.mkdir(parents=True)
        (dest / "army.lua").write_text(overlay(army, choice))
        print(f"--candidate review_{choice}={dest}")


EVENT = re.compile(r"debugstring EE-AI (\d+) p([23]) next next.print classic_lua review\.(\w+) ([^|]+)\|")


def decision(stream, seat, requested):
    events = {}
    times = set()
    for line in stream:
        if " review." not in line:
            continue
        event = EVENT.match(line)
        if not event or int(event[2]) != seat:
            continue
        if event[3] in events:
            raise ValueError("duplicate decision")
        times.add(int(event[1]))
        events[event[3]] = dict(field.split("=", 1) for field in event[4].split())
    if not events:
        return None
    if len(times) != 1 or not events.keys() >= {"state", "target", "force", "result"}:
        raise ValueError("incomplete decision")
    choices = events["target"].pop("choices").split(",")
    state = {k: int(v) for k, v in (events["state"] | events["target"] | events["force"]).items()}
    applied = requested if requested in choices else "classic"
    if (events["result"] != dict(requested=requested, applied=applied)
            or ("orders" in events) != (applied in ("press", "sweep"))):
        raise ValueError("request and applied order differ")
    return times.pop(), jev.position(state, choices), applied


def check_control(control, observed, *, before=None):
    """A branch can first change play at its decision. A fallback must stay identical throughout."""
    def ticks(folder):
        with (folder / "ticks").open("rb") as stream:
            return [line for line in stream if before is None or
                    int(re.search(rb"\bms=(\d+)", line)[1]) < before]

    def orders(folder):
        with (folder / "trace").open("rb") as stream:
            return [line for line in screen.accepted_orders(stream)
                    if before is None or int(line.split()[2]) < before]

    if ticks(control) != ticks(observed):
        raise ValueError(f"observation changed simulation ticks in {observed}")
    if orders(control) != orders(observed):
        raise ValueError(f"observation changed accepted orders in {observed}")


def collect(window, out):
    folders = {k: window / ("review_" + k) for k in jev.CHOICES if (window / ("review_" + k)).is_dir()}
    if "classic" not in folders:
        raise ValueError("need neutral review_classic branch")
    prices = screen.scorecard.exchange.prices()
    packets, keys = {}, []
    for seed, seat, games, end in screen.scorecard.exchange.matched([window / "verified", *folders.values()]):
        name = f"{seed}-p{seat}"
        control = window / "verified" / str(seed)
        save = games[0]
        reports = [json.loads((path / name / "report.json").read_text()) for path in folders.values()]
        snapshots = screen.matched_samples(reports, save["start_ms"], end)
        first, outcomes = None, {}
        for (action, path), game, samples in zip(folders.items(), games[1:], snapshots, strict=True):
            folder = path / name
            with (folder / "trace").open() as stream:
                event = decision(stream, seat, action)
            if action == "classic":
                first = event
            if (event is None) != (first is None) or (event and event[:2] != first[:2]):
                raise ValueError(f"different pre-decision states for {name}")
            check_control(control, folder, before=event[0] if event and event[2] != "classic" else None)
            if event and event[2] == action:
                outcomes[action] = screen.scorecard.position(path, name, game, seat, end, prices, samples=samples)
        if first is None:
            print(f"{name} had no eligible review", file=sys.stderr)
            continue
        at, packet, _ = first
        if not save["start_ms"] < at <= save["end_ms"]:
            raise ValueError("decision outside control window")
        packets[packet["id"]] = packet
        keys.append(dict(id=packet["id"], seed=seed, seat=seat, at_ms=at, checkpoint=save["sha256"],
                         scripted=jev.scripted(packet), outcomes=outcomes))
    if not keys:
        raise ValueError("no decisions")
    out.mkdir(parents=True)
    for file, data in (("positions.json", list(packets.values())), ("local-key.json", keys)):
        (out / file).write_text(json.dumps(data, indent=2) + "\n")
    print(f"{len(packets)} distinct decisions from {len(keys)} eligible seats")


def grade(folder, record):
    packets = json.loads((folder / "positions.json").read_text())
    keys = json.loads((folder / "local-key.json").read_text())
    decision_log = json.loads(record.read_text())
    matches = [p for p in packets if p["id"] == decision_log["id"]]
    if len(matches) != 1:
        raise ValueError("unknown decision")
    packet, = matches
    choice = jev.replay(packet, decision_log)
    if decision_log["source"] not in ("jev", "scripted"):
        raise ValueError("no decision to grade, only a fallback or a single legal action")
    metrics = ("result", "end_ms", "cutoff_ms", "citizens", "enemy_citizens", "lost_citizens",
               "enemy_lost_citizens", "strength", "enemy_strength", "economy", "income", "military_exchange",
               "net_advantage")
    writer = csv.writer(sys.stdout)
    writer.writerow(["seed", "seat", "plan", "selected", "scripted", *metrics, "source", "model"])
    for key in keys:
        if key["id"] != packet["id"]:
            continue
        if set(key["outcomes"]) != set(packet["choices"]):
            raise ValueError("play every offered branch before comparing outcomes")
        for action, data in key["outcomes"].items():
            writer.writerow([key["seed"], key["seat"], action, choice == action, key["scripted"] == action,
                             *(data[k] for k in metrics), decision_log["source"], decision_log.get("model", "")])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    sub.add_parser("prepare").add_argument("out", type=Path)
    export = sub.add_parser("collect")
    export.add_argument("window", type=Path)
    export.add_argument("out", type=Path)
    evaluate = sub.add_parser("grade")
    evaluate.add_argument("folder", type=Path)
    evaluate.add_argument("record", type=Path)
    args = parser.parse_args()
    if args.command == "prepare":
        prepare(args.out)
    elif args.command == "collect":
        collect(args.window, args.out)
    else:
        grade(args.folder, args.record)


if __name__ == "__main__":
    main()
