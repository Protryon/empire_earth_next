"""Compare wall recognition, subsequent targets and the original attacker's losses after a breach."""
from functools import partial
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_army_march as march
import farm_capacity as economy
import replay_panel as panel


def messages(lines, seat):
    prefix = f" p{seat} next next.print classic_lua "
    for line in lines:
        if prefix in line and line.startswith("EE-AI "):
            body = line.partition(prefix)[2].partition(" |")[0]
            yield int(line.split()[1]), body.split()[0], march.cf.play.KV(body)


def wall(lines, seat, start):
    key = f"EE-AI {start} p{3-seat} cp building.lost "
    losses = []
    for line in lines:
        if line.startswith(key):
            d = march.cf.play.KV(line)
            if (d["unit"].startswith(("b_wall_", "b_gate_")) and d["built"] in ("0", "1")
                    and d["last_owner"] == str(seat)):
                losses.append((d["id"], int(d["x"]), int(d["y"]), d["last"], int(d["built"])))
    if len(losses) != 1:
        raise ValueError("expected one wall or gate destroyed by the tested side")
    return losses[0]


def assignment(lines, seat, start):
    """Keep the original membership even when the dispatch predates the save."""
    lost = wall(lines, seat, start)
    target, x, y, _, _ = lost
    volleys = [d for ms, tag, d in messages(lines, seat)
               if tag == "fort.volley" and ms <= start and d["target"] == target]
    if not volleys or volleys[-1]["at"] != f"{x},{y}":
        raise ValueError("missing bombardment of this wall")
    order = volleys[-1]
    group, ids, key = order["group"], {}, None
    for ms, tag, d in messages(lines, seat):
        if ms > start or tag not in ("army.march", "push.sent", "party.sent") or d["id"] != group:
            continue
        if key is None:
            key = ms, tag, int(d["n"])
        if key != (ms, tag, int(d["n"])) or int(d.get("at", len(ids)+1)) != len(ids)+1:
            raise ValueError("ambiguous departure")
        for item in (d["ids"] if tag == "army.march" else d["members"]).split(","):
            uid, _, unit = item.partition(":")
            if not uid.isdecimal() or int(uid) <= 0 or uid in ids:
                raise ValueError("invalid departure member")
            ids[uid] = unit
    if not key or key[2] != len(ids):
        raise ValueError("incomplete departure")
    # A roster refresh can rename a unit after its upgrade.
    _, members = march.members_after_upgrades(lines, seat, group, key[0], ids)
    if order["gun"] not in members:
        raise ValueError("lead gun was not in the original party")
    return lost, order, ids, key[0]


def surviving(earlier, seat, start, anchor):
    """Count deaths through the breach tick, even if the group left before the save."""
    _, order, team, departed = anchor
    _, members = march.members_after_upgrades(earlier, seat, order["group"], departed, team)
    fallen = set()
    for ms, player, tag, _, data in march.escort.events(earlier, start+1):
        if ms < departed or player != seat or tag not in ("unit.death", "next.death"):
            continue
        original = members.get(data["id"])
        if original is None:
            continue
        if original in fallen:
            raise ValueError("duplicate pre-breach death")
        fallen.add(original)
    return len(team) - len(fallen)


def context(full, seat, start, evaluate):
    keep = (" fort.volley ", " army.march ", " army.swap ", " party.sent ", " push.sent ",
            " cp building.lost ", f" p{seat} cp unit.death ", f" p{seat} next next.death ")
    lines = [s for s in panel.replay.log.path_lines(full/"game.log")
             if any(token in s for token in keep) and int(s.split()[1]) <= start]
    return partial(evaluate, anchor=assignment(lines, seat, start), earlier=lines)


def passages(lines, seat, start, end, order, lost):
    target, x, y, _, _ = lost
    notice = None
    walls = set()
    first = None
    for ms, tag, d in messages(lines, seat):
        if not start <= ms < end or d.get("group") != order["group"]:
            continue
        if tag == "fort.passage" and d["target"] == target:
            if d["at"] != f"{x},{y}" or notice is not None:
                raise ValueError("ambiguous or displaced breach")
            notice = ms-start
        if tag == "fort.volley" and d["target"] != target:
            first = first or (ms, d["type"], d["at"])
            if d["type"].startswith(("b_wall_", "b_gate_")):
                tx, ty = map(int, d["at"].split(","))
                if (tx == x or ty == y) and 0 < max(abs(tx-x), abs(ty-y)) <= 10:
                    walls.add(d["target"])
    return dict(notice_ms=notice, next_ms=first[0]-start if first else None,
                next_type=first[1] if first else "", next_xy=first[2] if first else "",
                aligned_targets=len(walls))


def evaluate(lines, control, seat, start, draw_at, periods, *, anchor, earlier):
    lost, order, team, departed = anchor
    standing = surviving(earlier, seat, start, anchor)
    if wall(lines, seat, start) != lost:
        raise ValueError("different breach or different killer")
    prices = march.escort.exchange.prices()
    # Retain only pre-save upgrades that are absent from the shorter log.
    history = [s for s in earlier if " army.swap " in s and int(s.split()[1]) < start]
    events = history + [s for s in lines if " army.swap " not in s or int(s.split()[1]) >= start]
    for seconds in periods:
        end = start + seconds*1000
        # Exclude the common wall loss and all other activity on its tick.
        party = march.fight(events, seat, team, start+1, end, prices, group=order["group"], departed=departed)
        totals = economy.counter_pressure.engagement(lines, seat, start+1, end, prices)
        army = economy.facts(lines, seat, start+1, end)
        if party["dead"] > standing:
            raise ValueError("more deaths than surviving members")
        enemy = economy.windows.deliveries(lines, 3-seat, start+1, end)
        yield dict(seconds=seconds, group=order["group"], task=order["task"], target=lost[0],
                   xy=order["at"], completed=lost[4], gun=order["gun"], members=len(team), standing=standing,
                   **passages(lines, seat, start, end, order, lost),
                   **{"party_"+k: party[k] for k in ("dead", "lost", "killed", "exchange", "citizens",
                                                       "buildings", "towers", "dealt", "taken")},
                   **{k: totals[k] for k in ("enemy_citizens", "enemy_sites", "enemy_towers", "guns")},
                   **army, **economy.windows.deliveries(lines, seat, start+1, end),
                   **{"enemy_"+k: v for k, v in enemy.items()},
                   **economy.military_budget(lines, seat, start+1, end))


if __name__ == "__main__":
    panel.run(__doc__, "battery", evaluate, [90, 260], context=context)
