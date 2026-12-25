"""Perturb Classic's local random stream at the same emergency purchase on both branches."""
import argparse
import difflib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_siege_relief as relief

escort = relief.cf.escort
duel, log = escort.duel, relief.log
OFFSETS = (0, 1, 5, 10)
MARKER = "    local code, _, n = ai.train(stable,line,2)"


def inject(source, count, spend):
    if count not in OFFSETS or source.count(MARKER) != 1:
        raise ValueError("expected the lastPair pilot and a supported draw count")
    code = f'''    if not memory.pair_roll then
        local values = {{}}
        for i = 1, {count} do values[i] = ai.random(0,65535) end
        memory.pair_roll = true
        print(string.format("classic_lua siege.roll target=%d age=%d type=%s place=%d draw=%d values=%s",
            target.id,view.epoch,line,stable,{count},table.concat(values,",")))
    end
    if {"false" if spend else "true"} then return end
'''
    return source.replace(MARKER, code+MARKER)


def patches(source, folder):
    """Run each resulting patch after escort_trials/lastPair.patch."""
    folder.mkdir()
    before = source.read_text()
    for count in OFFSETS:
        for mode in ("save", "spend"):
            after = inject(before, count, mode == "spend")
            diff = difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                        "a/classic_lua/militia.lua", "b/classic_lua/militia.lua")
            (folder/f"{mode}{count}.patch").write_text("".join(diff))


def receipt(lines, seat, count, order):
    prefix = f"EE-AI {order.ms} p{seat} next next.print classic_lua siege.roll "
    markers = [l for l in lines if " siege.roll " in l]
    if len(markers) != 1 or not markers[0].startswith(prefix):
        raise ValueError("expected one draw at the original purchase")
    data = log.kv(markers[0])
    raw = data["values"]
    values = tuple(map(int, raw.split(","))) if raw else ()
    if (int(data["target"]) != order.gun or int(data["age"]) != order.age or int(data["draw"]) != count
            or len(values) != count or any(not 0 <= i < 65536 for i in values)):
        raise ValueError("wrong draw receipt")
    return values


def drift(zero, current, start, field):
    if len(zero) != len(current):
        raise ValueError("different trace lengths")
    first = None
    for (_, a), (_, b) in zip(zero, current, strict=True):
        if a["ms"] != b["ms"]:
            raise ValueError("different simulation clocks")
        if first is None and a[field] != b[field]:
            first = int(a["ms"]) - start
            if first < 0:
                raise ValueError("changed before the draw")
    return first


def position(base, pilot, checkpoint):
    info = json.loads((base/f"resume-{checkpoint}/verified.json").read_text())
    if not checkpoint <= info["at_ms"] < checkpoint+1000 or info["save"] != duel.copper.digest(
            base/f"checkpoint-{checkpoint}.sav"):
        raise ValueError("wrong emergency checkpoint")
    config = json.loads((base/"config.json").read_text())
    seed, = config["seeds"]
    seat = escort.breach_resume.replay_seat(config)
    prices = relief.exchange.prices()
    order = relief.first_purchase(log.path_lines(pilot/"game.log"), seat, prices)
    if not order or not info["at_ms"] < order.ms:
        raise ValueError("need a known purchase after the save")
    return info, seed, seat, prices, order


def verify(folder, base, info, seed, seat, stop):
    rec = json.loads((folder/"branch.json").read_text())
    if (rec["seat"] != seat or rec["seed"] != seed or rec["save"] != info["save"] or
            rec["at_ms"] != info["at_ms"] or not stop <= rec.get("stop_ms", rec["end_ms"]) <= rec["end_ms"] or
            rec["end_ms"] != duel.copper.read_result(folder)["game_ms"]):
        raise ValueError(f"wrong battle or time in {folder}")
    escort.verify_scripts(info, rec, seat, folder/"scripts", militia=True)
    ticks = duel.copper.compare(base, folder, allow_drift=True, trial_end_ms=rec["end_ms"])
    if ticks != rec["comparison"]:
        raise ValueError("branch trace changed")
    return rec["end_ms"]


def require_replay(original, folder, end):
    equal = duel.copper.compare(original, folder, allow_drift=True, trial_end_ms=end)
    if type(equal) is not int or equal == 0:
        raise ValueError("failed to replay the full start")


def compare(base, pilot, checkpoint, branches):
    info, seed, seat, prices, order = position(base, pilot, checkpoint)
    module = Path("scripts")/duel.ENGINES[seat-1]/"militia.lua"
    stop = order.ms + 180000
    checks, prefix = {}, ()
    for count in OFFSETS:
        for mode, original in (("save",base), ("spend",pilot)):
            folder = branches/f"{mode}{count}"
            end = verify(folder, base, info, seed, seat, stop)
            spend = mode == "spend"
            if (folder/module).read_text() != inject((pilot/module).read_text(), count, spend):
                raise ValueError("not the declared draw intervention")
            trace = duel.copper.sim_oracle.tick_lines(folder/"ticks")
            if count == 0:
                require_replay(original, folder, end)
                checks[mode] = trace
            lines = list(log.path_lines(folder/"game.log"))
            values = receipt(lines, seat, count, order)
            if values[:len(prefix)] != prefix:
                raise ValueError("different draws in a pair or inconsistent prefix")
            prefix = values
            if relief.first_purchase(lines, seat, prices) != (order if spend else None):
                raise ValueError("unexpected emergency payment")
            yield dict(seed=seed, seat=seat, save_ms=checkpoint, start_ms=order.ms, gun=order.gun, draw=count,
                       values="/".join(map(str, values)), policy=mode,
                       world_change_ms=drift(checks[mode], trace, order.ms, "oos"),
                       unit_change_ms=drift(checks[mode], trace, order.ms, "units")) | relief.observe(
                           lines, seat, order, stop, prices)


def races(base, pilot, checkpoint, branches):
    """Compare no intervention, one stable and parallel producers on the same save."""
    info, seed, seat, prices, order = position(base, pilot, checkpoint)
    stop = order.ms+300000
    if duel.copper.read_result(base)["game_ms"] < stop:
        raise ValueError("control ended too soon")
    for mode in ("home", "lastPair", "quickBuy"):
        folder = base if mode == "home" else branches/mode
        lines = list(log.path_lines(folder/"game.log"))
        new = relief.first_purchase(lines, seat, prices)
        if mode == "home":
            if new:
                raise ValueError("control spent on riders")
        else:
            end = verify(folder, base, info, seed, seat, stop)
            if not new or (new.ms, new.gun, new.age) != (order.ms, order.gun, order.age):
                raise ValueError("different first purchase opportunity")
            if mode == "lastPair":
                if new != order or duel.pair.fingerprint(pilot/"scripts") != duel.pair.fingerprint(folder/"scripts"):
                    raise ValueError("pilot scripts or order changed")
                require_replay(pilot, folder, end)
            elif new.price > order.price:
                raise ValueError("parallel training exceeded the budget")
        for seconds in (180, 300):
            yield dict(seed=seed, seat=seat, offset=int(base.parent.name[-2:]), save=checkpoint, policy=mode,
                       time=order.ms, gun=order.gun, units=new.units if new else 0, price=new.price if new else 0,
                       seconds=seconds) | relief.observe(lines, seat, order, order.ms+1000*seconds, prices)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(required=True, dest="cmd")
    make = sub.add_parser("patches", help=patches.__doc__)
    make.add_argument("source", type=Path, help="militia.lua with the original lastPair pilot")
    make.add_argument("folder", type=Path)
    for score in (sub.add_parser("score"), sub.add_parser("races", help=races.__doc__)):
        score.add_argument("output", type=Path)
        score.add_argument("--case", nargs=4, metavar=("SAVED_RUN", "FULL_PILOT", "REQUEST_MS", "BRANCHES"),
                           action="append", required=True)
    args = p.parse_args()
    if args.cmd == "patches":
        patches(args.source, args.folder)
    else:
        scorer = compare if args.cmd == "score" else races
        rows = [r for a,b,t,d in args.case for r in scorer(Path(a),Path(b),int(t),Path(d))]
        key = "save_ms" if args.cmd == "score" else "save"
        keys = {(r["seed"], r["seat"], r[key]) for r in rows}
        if len(keys) != len(args.case):
            p.error("repeated decision")
        relief.cf.panel.write(args.output, rows)
        print(len(rows), "observations on", len(keys), "saved decisions")


if __name__ == "__main__":
    main()
