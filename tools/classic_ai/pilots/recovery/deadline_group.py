"""Follow an undersized army on the same map after its recruitment deadline."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march
import farm_capacity as economy
import replay_panel as panel


def dispatch(lines, seat, start):
    """Load the paid units that actually left. The request can be much larger."""
    key = None
    members = {}
    for ms, body, d in march.decisions(lines, seat):
        if ms != start or not body.startswith("army.march "):
            continue
        if key is None:
            key = d["id"], int(d["n"])
        if (d["id"], int(d["n"])) != key or int(d["at"]) != len(members) + 1:
            raise ValueError("ambiguous dispatch")
        for item in d["ids"].split(","):
            unit, name = item.split(":")
            if not unit.isdecimal() or int(unit) < 1 or unit in members or name in ("", "-"):
                raise ValueError("invalid member")
            members[unit] = name
    if not key or key[1] != len(members):
        raise ValueError("missing dispatch")
    return key[0], members


def match(lines, seat, start, group, members):
    """An ineligible party must repeat the army decision instead."""
    units = []
    ready = None
    task = None
    marched = False
    for ms, body, d in march.decisions(lines, seat):
        if ms != start or d.get("id") != group:
            continue
        if body.startswith("army.reserve "):
            if int(d["first"]) != len(units) + 1 or ready is not None and ready != int(d["ready"]):
                raise ValueError("incomplete guard roster")
            ready = int(d["ready"])
            units.extend(d["units"].split(","))
        if body.startswith("army.task "):
            if task is not None:
                raise ValueError("ambiguous task")
            task = (body.split()[3], d)
        if body.startswith("army.march "):
            marched = True
    if not units:
        departing, team = dispatch(lines, seat, start)
        if (departing != group or list(team.items()) != list(members.items())
                or task and (task[0] in ("reserve", "pool") or task[1].get("units") != str(len(members)))):
            raise ValueError("different departing members")
        return "march"
    if (marched or units != list(members) or not 0 < ready <= len(units)
            or not task or task[0] not in ("pool", "reserve")
            or task[1].get("mission") != "1" or task[1].get("units") != str(len(units))
            or task[1].get("ready") != str(ready)):
        raise ValueError("guard task or members changed")
    return task[0]


def hostile_losses(lines, seat, start, end):
    """Separate credited citizen kills from all on-map worker deaths."""
    totals = {seat: 0, 3-seat: 0}
    for ms, player, verb, _, d in march.escort.events(lines, end):
        if (ms >= start and player in totals and verb == "next.death" and d["unit"] == "citizen"
                and d["killer"].startswith(f"{3-player}:")):
            totals[player] += 1
    return dict(killed_by_enemy=totals[seat], killed_by_us=totals[3-seat])


def evaluate(lines, control, seat, start, draw_at, periods):
    if draw_at != start:
        raise ValueError("draw at dispatch")
    group, team = dispatch(lines if control is None else control, seat, start)
    task = match(lines, seat, start, group, team)
    prices = march.escort.exchange.prices()
    for seconds in periods:
        end = start + seconds * 1000
        fight = march.fight(lines, seat, team, start, end, prices, group=group)
        losses = economy.counter_pressure.engagement(lines, seat, start, end, prices)
        yield dict(seconds=seconds, group=group, units=len(team), task=task, members="/".join(team),
                   **{"party_" + key: value for key, value in fight.items()},
                   **{key: losses[key] for key in ("enemy_citizens", "enemy_sites", "enemy_towers")},
                   **hostile_losses(lines, seat, start, end),
                   **economy.facts(lines, seat, start, end),
                   **economy.windows.deliveries(lines, seat, start, end),
                   **economy.military_budget(lines, seat, start, end))


if __name__ == "__main__":
    panel.run(__doc__, "departure", evaluate, [90, 300])
