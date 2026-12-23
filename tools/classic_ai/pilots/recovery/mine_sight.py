"""Join passive Classic mine observations to the launches that could use them."""
import argparse
from collections import defaultdict
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import raid_parties
import territory_rows
import window_pairs
import worker_orders


def survey(lines, seat, end, remembered):
    seen = defaultdict(dict)
    looks, responses = {}, set()

    def capture():
        for line in lines:
            event = worker_orders.EVENT.match(line)
            if event and int(event[1]) <= end and int(event[2]) == seat and event[4] == "next.print":
                msg = event[5].removeprefix("classic_lua ")
                if msg.startswith(("ore.look ", "ore.seen ", "ore.memory ", "army.raid response ")):
                    d = game_log.kv(msg)
                    key = int(event[1]), d["id"]
                    if msg.startswith("army.raid"):
                        responses.add(key)
                    elif msg.startswith("ore.look"):
                        if remembered or key in looks:
                            raise ValueError(f"unexpected declaration at {key}")
                        looks[key] = d
                    else:
                        if (msg.startswith("ore.memory") != remembered or d["site"] in seen[key]
                                or d["kind"] not in ("gold", "iron") or int(d["crew"]) < 2
                                or not 0 <= int(d["cover"]) <= int(d["near"])
                                or not 0 <= int(d["age"] if remembered else 0) <= 180000):
                            raise ValueError(f"invalid mine record at {key}")
                        seen[key][d["site"]] = d
            yield line

    for raid in raid_parties.measure(capture(), seat, end):
        key = raid["at_ms"], raid["group"]
        if key in responses:
            responses.remove(key)
            continue
        sites = list(seen.pop(key, {}).values())
        sites.sort(key=lambda d: int(d["site"]))
        clear = sum(int(d["near"]) == 0 for d in sites)
        exposed = sum(int(d["cover"]) == 0 for d in sites)
        row = dict(at_ms=raid["at_ms"], group=key[1], sent=raid["sent"], visible=None, busy=None,
                   staffed=None, multiple=None, reachable=len(sites), clear=clear, outside=exposed)
        if not remembered:
            if key not in looks:
                raise ValueError(f"missing look at {key}")
            d = looks.pop(key)
            values = tuple(int(d[k]) for k in ("land", "open", "outside"))
            if (values != (len(sites), clear, exposed) or not 0 <= int(d["busy"]) <= int(d["seen"])
                    or not len(sites) <= int(d["pair"]) <= int(d["single"])):
                raise ValueError(f"incorrect mine total at {key}")
            row.update(visible=d["seen"], busy=d["busy"], staffed=d["single"], multiple=d["pair"])
        yield dict(**row, sites="/".join(
            f"{d['kind']}-{d['site']}-{d['crew']}-{d.get('age', 0)}-{d['near']}-{d['cover']}" for d in sites))
    if looks or seen or responses:
        raise ValueError("mine observations without matching launch")


def records(path):
    config, seed, _, end = arrivals.source(path)
    seat = config["candidate_seat"]
    ticks = (path / "ticks").read_bytes()
    if not ticks or not (territory_rows.control_folder(config) / "ticks").read_bytes().startswith(ticks):
        raise ValueError(f"observation changed play on {seed}")
    label = path.parent.name
    if label not in ("orelookwatch", "oreholdwatch"):
        raise ValueError(f"expected a passive probe, got {label}")
    for data in survey(game_log.path_lines(path / "game.log"), seat, end, label == "oreholdwatch"):
        yield dict(seed=seed, seat=seat, policy=label, end_ms=end, **data)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("watch", nargs="+", type=Path)
    opts = parser.parse_args()
    rows = [row for path in opts.watch for row in records(path)]
    if not rows or len({(r["seed"], r["seat"], r["policy"], r["at_ms"]) for r in rows}) != len(rows):
        parser.error("expected a unique row per launch")
    window_pairs.write(sys.stdout, rows)
