"""Audit the first outpost guard and follow its soldiers and mine on both branches."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mine_casualties
import transfer_stops as stops


def post(events):
    start, site, troops, details = None, None, (), {}
    for ms, body in events:
        if body.startswith("next next.print classic_lua dispatch.watch "):
            if start is not None:
                break
            data = stops.game_log.kv(body)
            start, site, group = ms, int(data["site"]), data["id"]
            troops = tuple(map(int, data["ids"].split(",")))
            if len(set(troops)) != len(troops):
                raise ValueError("repeated guard")
            details = dict(workers=data["workers"], home=data["home"], kind=data["kind"], at=data["at"])
        elif body.startswith("next next.print classic_lua dispatch.unwatch "):
            data = stops.game_log.kv(body)
            if start is None or group != data["id"] or site != int(data["site"]) or ms < start:
                raise ValueError("unmatched end of watch")
            details.update(stood_down=ms, reason=data["why"], reached=data["reached"], left=data["n"])
            break
    return start, site, troops, details


def duty(events, losses, troops, site, start, stop):
    contacted, dead, raids, pushes = set(), set(), set(), set()
    prefix = "next next.print classic_lua "
    for ms, body in events:
        if not start <= ms < stop:
            continue
        if body.startswith("combat hit "):
            source = int(stops.game_log.kv(body)["source"])
            if source in troops:
                contacted.add(source)
        elif body.startswith((prefix + "push.sent ", prefix + "party.sent ")):
            ids = set(map(int, stops.game_log.kv(body)["members"].split(",")))
            target = pushes if body.startswith(prefix + "push.sent ") else raids
            target.update(ids.intersection(troops))
        elif body.startswith("cp unit.death "):
            unit = int(stops.game_log.kv(body)["id"])
            if unit in troops:
                dead.add(unit)
    times = [d["at_ms"] for d in losses if start <= d["at_ms"] < stop and d["site"] == site]
    return dict(guards_hit_enemy=len(contacted), guards_dead=len(dead), miners_lost=len(times),
                raiders=len(raids), assault=len(pushes), deployed=len(raids | pushes),
                first_loss_ms=min(times, default=None))


def measure(root, a, b, prices):
    seat, end = int(a["seat"]), int(a["sample_ms"])
    paths = [root / row["seed"] / f"{seat}-{row['policy']}" for row in (a, b)]
    logs = [list(stops.game_log.path_lines(p / "game.log")) for p in paths]
    history = [list(stops.trace(lines, seat, end)) for lines in logs]
    if post(history[0])[0] is not None:
        raise ValueError("unexpected watch in control")
    at, site, troops, details = post(history[1])
    ticks = [(p / "ticks").read_bytes().splitlines() for p in paths]
    stops.town.joined_fights.verify_ticks(*ticks, at)
    for row, lines, events in zip((a, b), logs, history, strict=True):
        result = dict(seed=row["seed"], seat=seat, control=a["policy"], trial=b["policy"], policy=row["policy"],
                      end_ms=end, at_ms=at, site=site, troops=" ".join(map(str, troops)))
        if at is not None:
            if row is b:
                result.update(details)
            losses = list(mine_casualties.history(lines, seat))
            for seconds in (300, 600, 1200):
                stop = at + seconds * 1000
                if stop <= end:
                    fields = duty(events, losses, troops, site, at, stop)
                    fields.update(stops.town.window(lines, seat, at, stop, prices))
                    result.update({f"{k}_{seconds}": v for k, v in fields.items()})
        yield result


if __name__ == "__main__":
    stops.report(__doc__, measure)
