"""Reconcile a Classic direct anti-siege decision with its accepted attack order."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_orders

TAG = "classic_lua siege.respond "


def check(stamp, data, last):
    """Older reports counted the whole selection in sent, even units already attacking."""
    if not last or last[:2] != (stamp, "attack"):
        raise ValueError("missing anti-siege command")
    cmd = last[2]
    if cmd["result"] != "ok" or cmd["a"] != data["target"]:
        raise ValueError("wrong order for siege response")
    accepted = int(cmd["n"])
    selected = int(data.get("selected", data["sent"]))
    cavalry = int(data["cavalry"])
    continuing = eligible = None
    if not 0 < accepted <= selected or not 0 <= cavalry <= selected:
        raise ValueError("bad selection or admitted force")
    if "selected" in data or "eligible" in data or "continuing" in data:
        if not {"selected", "eligible", "continuing"}.issubset(data):
            raise ValueError("incomplete anti-siege receipt")
        continuing, eligible = int(data["continuing"]), int(data["eligible"])
        if int(data["sent"]) != accepted or not 0 <= continuing <= selected-accepted or selected > eligible:
            raise ValueError("counterattack disagrees with command receipt")
    return dict(ms=stamp, target=int(data["target"]), selected=selected, cavalry=cavalry,
                accepted=accepted, continuing=continuing, eligible=eligible, first=int(cmd["first"]))


def orders(lines, seat):
    last = None
    for raw in lines:
        m = worker_orders.EVENT.match(raw.removeprefix("debugstring "))
        if not m or int(m[2]) != seat:
            continue
        stamp = int(m[1])
        fields = m[5].partition(" |")[0]
        if m[4] == "next.cmd":
            last = stamp, fields.partition(" ")[0], worker_orders.game_log.kv(fields)
        elif m[4] == "next.print" and fields.startswith(TAG):
            yield check(stamp, worker_orders.game_log.kv(fields), last)
            last = None


def verify_trace(old, new, seat):
    """Require byte-identical replay after translating only the observed seat's new fields."""
    if (old/"ticks").read_bytes() != (new/"ticks").read_bytes():
        raise ValueError("counterattack instrumentation changed simulation ticks")
    before = (old/"game.log").read_bytes()
    after = (new/"game.log").read_bytes()
    records = list(orders(after.decode(errors="replace").splitlines(), seat))
    tag = re.escape(f" p{seat} next next.print {TAG}".encode())
    fields = tag + (rb"target=\d+ type=\S+ sent=\d+ cavalry=(\d+) selected=(\d+) continuing=\d+ eligible=\d+")
    def legacy(m):
        return m[0].partition(b" sent=")[0] + b" sent=" + m[2] + b" cavalry=" + m[1]
    restored, changes = re.subn(fields, legacy, after)
    if not records or changes != len(records) or before != restored:
        raise ValueError("counterattack trace missing or changed outside receipt")
    return counts(records)


def counts(records):
    singles = [r["first"] for r in records if r["accepted"] == 1]
    return dict(responses=len(records), targets=len({r["target"] for r in records}),
                selected=sum(r["selected"] for r in records), selected_one=sum(r["selected"] == 1 for r in records),
                accepted=sum(r["accepted"] for r in records), single=len(singles), unique_single=len(set(singles)),
                first_ms=records[0]["ms"] if records else None,
                first_order=records[0]["accepted"] if records else 0)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("log", type=Path)
    p.add_argument("--seat", type=int, required=True)
    p.add_argument("--compare", type=Path, help="previous game.log with adjacent ticks to verify logging only")
    args = p.parse_args()
    if args.compare:
        if args.log.name != "game.log" or args.compare.name != "game.log":
            p.error("--compare requires two game.log paths")
        print(verify_trace(args.compare.parent, args.log.parent, args.seat))
    else:
        print(counts(list(orders(worker_orders.game_log.path_lines(args.log), args.seat))))
