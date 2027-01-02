"""Track the first exposed crew in both branches, including later work at a different mine."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer_stops as stops
import retreat_audit
import stockpiles


def withdrawal(events):
    """The printed roster must match a successful move at the same time."""
    members = move = None
    kv = stops.game_log.kv
    for ms, body in events:
        if body.startswith("next next.members move "):
            members = ms, kv(body)
        elif body.startswith("next next.cmd "):
            move = (ms, kv(body), members) if body.startswith("next next.cmd move ") else None
            members = None
        elif body.startswith(("next next.print classic_lua mine.leave ", "next next.print classic_lua mine.pull ",
                              "- next.print classic_lua mine.pull ")):
            data = kv(body)
            crew = tuple(map(int, data["ids"].split(",")))
            if not move or move[0] != ms or len(crew) != len(set(crew)):
                raise ValueError("missing move or duplicate worker")
            _, cmd, listed = move
            digest = retreat_audit.fingerprint(crew)
            if (cmd["result"] != "ok" or int(cmd["n"]) != len(crew) or cmd["ids"] != digest
                    or int(cmd["first"]) != crew[0] or data["to"] != cmd["a"] + "," + cmd["b"]):
                raise ValueError("wrong crew or destination")
            if len(crew) > 1 and (not listed or listed[0] != ms or listed[1]["units"] != data["ids"]
                                  or listed[1]["ids"] != digest):
                raise ValueError("wrong member list")
            return ms, data, crew
    return None, {}, ()


def follow(events, crew, kind, start, stop, *, opponent=None):
    """Keep all recorded deaths separate from kills by the paired opponent."""
    result = stops.outcomes(events, crew, start, stop)
    ore = {"gold": "5", "iron": "6", "stone": "4"}[kind]
    paid, same, amount = set(), set(), 0
    killed = set()
    for ms, body in events:
        if not start <= ms < stop:
            continue
        if opponent is not None and body.startswith("next next.death unit=citizen "):
            d = stops.game_log.kv(body)
            if (d.get("killer", "").partition(":")[0] == str(opponent)
                    and not stops.game_log.off_map_citizen(body) and int(d["id"]) in crew):
                killed.add(int(d["id"]))
        elif body.startswith("- deposit "):
            d = stops.game_log.kv(body)
            unit, count = int(d["unit"]), int(d["amount"])
            if unit in crew and count > 0:
                if d["res"] != "3":
                    paid.add(unit)
                if d["res"] == ore:
                    same.add(unit)
                    amount += count
    result.update(nonwood_payers=len(paid), ore_payers=len(same), same_ore=amount)
    if opponent is not None:
        result["killed_by_opponent"] = len(killed)
    return result


def bills(lines, seat, start, stop):
    """Charges are batched. Keep the exact endpoints of the contributing periods."""
    spending = stockpiles.Spending(stop)
    opening = end = None
    for line in lines:
        if f" p{seat} cp spend " not in line:
            continue
        event = stops.town.local_bank.TRACE.match(line)
        if not event or int(event[2]) != seat:
            continue
        ms = int(event[1])
        if ms >= stop:
            break
        wood = int(stops.game_log.kv(event[3])["w"])
        if ms < start:
            opening = ms, wood
        else:
            spending.add(seat, ms, event[3])
            end = ms, wood
    if not opening or not end or start-opening[0] > 32_000 or stop-end[0] > 32_000:
        raise ValueError("missing spending periods around the withdrawal")
    return dict(bills_from=opening[0], bills_to=end[0], initial_wood=opening[1], final_wood=end[1],
                paid_wood=spending.totals[seat]["wood"])


def measure(root, a, b, prices, windows=(120, 300, 600, 1200)):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    history = [list(stops.trace(lines, seat, end)) for lines in logs]
    if withdrawal(history[0])[0] is not None:
        raise ValueError("unexpected control withdrawal")
    at, data, crew = withdrawal(history[1])
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, events in zip((a, b), logs, history, strict=True):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=at, crew=" ".join(map(str, crew)), size=len(crew))
        if at is not None:
            result.update({k: data[k] for k in ("site", "kind", "at", "to")})
            result.update({k: data.get(k) for k in ("foes", "guards", "gun", "tower")})
            for seconds in windows:
                stop = at + seconds * 1000
                if stop <= end:
                    fields = follow(events, crew, data["kind"], at, stop, opponent=3 - seat)
                    fields.update(bills(lines, seat, at, stop))
                    fields.update(stops.town.window(lines, seat, at, stop, prices))
                    result.update({f"{k}_{seconds}": v for k, v in fields.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
