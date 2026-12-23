"""Compare a tower targeted by a Classic town attack with its original replay."""
import argparse
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import arrivals
import game_log
import metal_crews
import territory_rows


def losses(events, owner):
    for ms, verb, body in events:
        if verb == "building.lost" and body.startswith("unit=b_guard_tower_"):
            d = game_log.kv(body)
            if d["built"] == "1" and int(d["last_owner"]) == owner:
                yield ms, int(d["id"]), d["unit"], f"{d['x']},{d['y']}", int(d["last"])


def assaults(events):
    """Only a target announcement made by a new town attack counts."""
    groups = {}
    for ms, verb, body in events:
        if verb != "next.print":
            continue
        if body.startswith("classic_lua push.guns "):
            d = game_log.kv(body)
            group, sent, selected, candidates, owned = (
                int(d[k]) for k in ("id", "sent", "selected", "candidates", "owned"))
            if not 0 <= selected <= candidates <= owned or sent < selected or sent < 1 or group in groups:
                raise ValueError(f"bad siege roster at {ms}")
            groups[group] = dict(launch=ms, group=group, sent=sent, selected=selected, candidates=candidates,
                                 owned=owned, targets=[])
        if body.startswith("tactics siege group="):
            d = game_log.kv(body)
            group = int(d["group"])
            attack = groups.get(group)
            if not attack or not 0 < int(d["siege"]) <= attack["selected"] or ms < attack["launch"]:
                raise ValueError(f"unmatched siege order at {ms}")
            attack["targets"].append((ms, d["target"], d["at"], d["from"]))
    yield from groups.values()


def match(attack, before, after):
    """Link by type and tile in the trial. Require the same ID in the reference."""
    groups = {k: v for k, v in attack.items() if k != "targets"}
    for ms, kind, xy, firing in attack["targets"] or [(None, "", "", "")]:
        actual = ident = final = baseline = None
        if ms is not None:
            hits = [item for item in after if item[0] >= ms and item[2:4] == (kind, xy)]
            if len(hits) > 1:
                raise ValueError(f"ambiguous target at {xy}")
            if hits:
                actual, ident, _, _, final = hits[0]
                old = [r[0] for r in before if r[1:4] == (ident, kind, xy)]
                if len(old) > 1:
                    raise ValueError(f"duplicate building loss for {ident}")
                baseline = old[0] if old else None
        yield dict(**groups, aim_ms=ms, target=kind, at=xy, firing=firing, tower_id=ident, last_attacker=final,
                   lost_ms=actual, control_lost_ms=baseline, earlier_ms=baseline - actual if baseline is not None else None)


def shots(folder):
    config, seed, start, end = arrivals.source(folder)
    seat = config["candidate_seat"]
    reference = territory_rows.control_folder(config)

    def events(root, player):
        return (r for r in metal_crews.events(game_log.path_lines(root / "game.log"), player, end) if start <= r[0])

    before, after = (list(losses(events(f, 3 - seat), seat)) for f in (reference, folder))
    groups = list(assaults(events(folder, seat)))
    if not groups:
        raise ValueError(f"no town attack on {seed}")
    for attack in groups:
        for row in match(attack, before, after):
            yield dict(seed=seed, seat=seat, start_ms=start, end_ms=end, **row)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("games", type=Path, nargs="+")
    args = parser.parse_args()
    if len({f.resolve() for f in args.games}) != len(args.games):
        parser.error("duplicate game")
    rows = [row for f in args.games for row in shots(f)]
    writer = csv.DictWriter(sys.stdout, rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
