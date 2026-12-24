"""Replay the first changed long repair and follow the same two citizens and building."""
import argparse
import csv
from pathlib import Path
import sys
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import building_pressure as pressure
import copper_decisions as decisions

panel = decisions.panel
LOG = panel.audit.LOG
ORDERS = pressure.worker_orders
SPAN = 600_000
ANCHOR = "    if view.time % 30000 < 1000 then R.supply(view, memory) end\n"
PROBE = """    if view.time >= START and view.time < STOP then
        local site = ai.unit(SITE)
        local function status(id)
            local u = ai.unit(id)
            if not u then return "absent/-1/-1" end
            local distance = -1
            if site and u.x and site.x then
                local dx, dy = u.x - site.x, u.y - site.y
                distance = dx*dx + dy*dy
            end
            return string.format("%s/%d/%d", u.action or "-", u.target or -1, distance)
        end
        print(string.format("classic_lua repair.watch id=%d built=%d hp=%d first=%s second=%s",
            SITE, site and (site.built and 1 or 0) or -1, site and site.hp or -1,
            status(FIRST), status(SECOND)))
    end
"""


def watch(main, first):
    """Read own records after all decisions, without storing any new AI state."""
    if main.count(ANCHOR) != 1:
        raise ValueError("expected one end of step")
    probe = PROBE
    for token, val in (("SITE", first["site"]), ("FIRST", first["walking"]), ("SECOND", first["unit"]),
                       ("START", first["time"]), ("STOP", first["time"]+SPAN)):
        probe = probe.replace(token, str(int(val)))
    return main.replace(ANCHOR, ANCHOR+probe)


def observations(lines, seat, first, end):
    at, site = first["time"], first["site"]
    stop = min(at+SPAN, end)
    data = {"span_ms": stop-at, "report_ms": None, "built_ms": None, "gone_ms": None}
    for prefix in ("first", "second"):
        data.update({prefix+"_"+k: None for k in ("action", "distance2", "near_ms", "work_ms")})
    for line in lines:
        if " next.print classic_lua repair.watch " not in line:
            continue
        event = ORDERS.EVENT.match(line)
        if not event or int(event[2]) != seat:
            raise ValueError("wrong observer")
        ms = int(event[1])
        if ms >= stop:
            continue
        d = LOG.kv(event[5])
        if (int(d["id"]) != site or ms < at or
                (ms != at if data["report_ms"] is None else not 0 < ms-data["report_ms"] < 3000)):
            raise ValueError("unexpected repair sampling clock or site")
        data["report_ms"] = ms
        if ms == at and int(d["built"]) != first["built"]:
            raise ValueError("site changed during the decision")
        if int(d["built"]) == 1:
            data["built_ms"] = data["built_ms"] or ms
        if int(d["built"]) == -1:
            data["gone_ms"] = data["gone_ms"] or ms
        for who in ("first", "second"):
            action, target, distance = d[who].split("/")
            if ms == at:
                data[who+"_action"] = action
                data[who+"_distance2"] = int(distance)
            if 0 <= int(distance) <= 36:
                data[who+"_near_ms"] = data[who+"_near_ms"] or ms
            if action == "build" and int(target) == site:
                data[who+"_work_ms"] = data[who+"_work_ms"] or ms
    if data["report_ms"] is None or stop-data["report_ms"] > 3000:
        raise ValueError("short observation")
    return data


def history(lines, seat, first, end):
    at, site, one, two = (first[k] for k in ("time", "site", "walking", "unit"))
    stop = min(at+SPAN, end)
    histories = ORDERS.order_summary(lines, seat, history_for={one, two})["histories"]
    orders = [o for o in histories[one]["orders"] if o["ms"] <= at]
    trips = [o for o in orders if o["action"] == "repair" and o["a"] == site]
    if not trips or at-trips[-1]["ms"] > 180000:
        raise ValueError("no preceding accepted repair by the first helper")
    after = [o for o in histories[two]["orders"] if at <= o["ms"] < stop]
    jobs = [o for o in after if o["action"] != "stop"]
    out = dict(previous_ms=trips[-1]["ms"], last_order=orders[-1]["action"],
               still_assigned=int(orders[-1] == trips[-1]), next_order=jobs[0]["action"] if jobs else None,
               next_order_ms=jobs[0]["ms"] if jobs else None,
               next_target=jobs[0]["a"] if jobs else None, lost_ms=None, lost_built=None,
               first_dead=None, second_dead=None, second_deposited=0)
    for line in lines:
        if f" p{seat} " not in line:
            continue
        event = ORDERS.EVENT.match(line)
        if not event or not at <= int(event[1]) < stop:
            continue
        ms, verb = int(event[1]), event[4]
        if verb == "building.lost":
            d = LOG.kv(event[5])
            if int(d["id"]) == site:
                out.update(lost_ms=ms, lost_built=int(d["built"]))
        elif verb == "next.death":
            victim = int(LOG.kv(event[5]).get("id", -1))
            if victim in (one, two):
                out["first_dead" if victim == one else "second_dead"] = ms
        elif verb == "deposit":
            d = LOG.kv(event[5])
            if int(d["unit"]) == two:
                out["second_deposited"] += int(d["amount"])
    return out


def plan(bank, seed, off):
    """Prefer the foundation rule when it changes the same first order."""
    checked = {}
    for change in ("frontbuild", "frontstore"):
        path = bank/f"rng{change}{off:02d}"/str(seed)
        seat = 2 if seed == 1323416794 else 1+seed%4//2
        first = next(decisions.receipts(LOG.path_lines(path/"game.log"), seat, change, {}), None)
        if not first:
            continue
        signature = tuple(sorted(first.items()))
        home = bank/f"rnghome{off:02d}"/str(seed)
        orders = [pressure.commands(LOG.path_lines(p/"game.log"), seat) for p in (home, path)]
        effect = pressure.verify_repair(*orders, first["time"], dict(worker=str(first["unit"]), id=str(first["site"])))
        if signature in checked:
            # Count one event only after confirming the whole local window is identical.
            def prefix(p):
                for line in LOG.path_lines(p/"game.log"):
                    if int(line.split()[1]) >= first["time"]+SPAN:
                        break
                    yield line
            if list(prefix(path)) == list(prefix(checked[signature])):
                continue
        checked[signature] = path
        meta = dict(seed=seed, seat=seat, offset=off, trial=change, effect=effect, **first)
        yield meta, home, path


def replay(args):
    for seed in args.seeds:
        for cue, home, trial in plan(args.bank, seed, args.offset):
            seat = cue["seat"]
            stop = min(panel.audit.bank.duel.copper.read_result(p)["game_ms"] for p in (home, trial))
            for policy, original in (("home", home), (cue["trial"], trial)):
                suffix = f"{args.offset:02d}"
                label = f"rngwatch{cue['trial']}{policy}{seed}o{suffix}"
                if args.prepare:
                    output = args.prepare/label
                    output.mkdir()
                    source = args.prepare/f"rng{policy}{suffix}"
                    # Preserve the original single-byte comments as well as the draw hook.
                    main = (source/"main.lua").read_bytes().decode("latin-1")
                    (output/"main.lua").write_bytes(watch(main, cue).encode("latin-1"))
                    if policy != "home":
                        (output/"civ.lua").write_bytes((source/"civ.lua").read_bytes())
                    print(label, seed, seat)
                    continue
                folder = args.root/label/str(seed)
                panel.audit.check_replay(SimpleNamespace(path=folder, seat=seat), original, observation="repair.watch")
                observed = observations(LOG.path_lines(folder/"game.log"), seat, cue, stop)
                records = history(list(LOG.path_lines(original/"game.log")), seat, cue, stop)
                yield cue | dict(policy=policy) | observed | records


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("seeds", type=int, nargs="+")
    parser.add_argument("--offset", type=int, default=0)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--root", type=Path)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    cases = list(replay(args))
    if not args.prepare:
        panel.write(args.out, cases)
