"""Check when a newly visible enemy tower first reaches building memory."""
import argparse
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import cavalry_contacts as cavalry

orders = cavalry.orders


def observe(source):
    step = "function M.step(view, mem, setup, full_post, siege)\n"
    if source.count(step) != 1:
        raise ValueError("missing or ambiguous group step")
    note = (HERE / "cavalry_trials" / "observe.lua.in").read_text()
    return source.replace(step, step+note)


def timeline(lines, side, expected):
    """A remembered tower could already be there when the order system sees it."""
    opened, known = {}, set()
    for line in lines:
        if "classic_lua fort.sight " not in line and "classic_lua fort.recall " not in line:
            continue
        prefix, message = line.split("classic_lua fort.", 1)
        _, _, stamp, seat, *_ = prefix.split()
        if seat != f"p{side}":
            raise ValueError("wrong observer")
        name, *fields = message.split(" |", 1)[0].split()
        data = dict(field.split("=", 1) for field in fields)
        key = int(data["tower"])
        if name == "sight":
            if key in opened or int(stamp) != int(data["visible"]) or data["type"] not in cavalry.s.TOWERS:
                raise ValueError("invalid first sight")
            opened[key] = data
        else:
            if key not in opened or key in known or int(stamp) != int(data["available"]) or int(data["seen"]) > int(stamp):
                raise ValueError("invalid memory update")
            known.add(key)
            row = opened[key]
            row.update(available=stamp, seen=data["seen"], delay_ms=int(stamp)-int(row["visible"]))
    if known != opened.keys() or len(known) != expected:
        raise ValueError("missing tower or memory update")
    return list(opened.values())


def defended():
    return [(m, b) for m, b in cavalry.light() if m["cover"]]


def prepare(folder, group):
    folder.mkdir(parents=True, exist_ok=True)
    cases = orders.schedule(defended(), True)
    with (folder / "cases.json").open("x") as out:
        json.dump([b.record() for b in cases], out)
    with (folder / "observe.lua").open("x") as out:
        out.write(observe(group.read_text()))


def report(folder, group, original):
    selected = defended()
    trial = folder / "check"
    watch = folder / "observe.lua"
    if watch.read_text() != observe(group.read_text()):
        raise ValueError("observation changed the controller")
    full = list(cavalry.light())
    a = orders.source(original, orders.schedule(full, True), group)
    b = orders.source(trial, orders.schedule(selected, True), watch)
    if a != b:
        raise ValueError("different simulators, scripts or maps")
    before = [r for (m, _), r in zip(full, orders.scout.score.score(original, quiet=True), strict=True) if m["cover"]]
    after = orders.scout.score.score(trial, quiet=True)
    rows = []
    for i, pair in enumerate(orders.compare(selected, before, after)):
        if any(pair[k] != pair["new_"+k] for k in orders.MEASURES):
            raise ValueError("the observer changed the battle")
        with (trial / f"{i:05}" / "trace").open() as stream:
            visible = timeline(stream, pair["side"], pair["cover"])
        for event in visible:
            rows.append(dict(selected[i][0], side=pair["side"], site=pair["site"], **event))
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("script", type=Path)
    parser.add_argument("--report", nargs=2, type=Path, metavar=("UNOBSERVED", "CSV"))
    args = parser.parse_args()
    if args.report:
        source, out = args.report
        orders.scout.score.csv_file(out, report(args.folder, args.script, source))
    else:
        prepare(args.folder, args.script)


if __name__ == "__main__":
    main()
