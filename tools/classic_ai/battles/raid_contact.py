"""Recreate three raiding parties on open ground against a guarded crew."""

import argparse
from collections import Counter
from dataclasses import replace
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bombardment
import scenarios as s
import score
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
import game_log

SECONDS = 180
# Order in the unit lists matters for deployment and for movement receipts.
V, C, P, L = "inf05_viking", s.CATAPHRACT, s.PIKEMAN, s.LONGBOW
F, T, A, R = s.PIKE, s.TREBUCHET, "arch06_cavalry_archer", s.ROYAL
# Party 29 on 57913 used the experimental Pikeman purchase.
# Party 40 on 57913 and party 47 on 57912 used ordinary purchases.
PARTIES = {
    "mounted": (V, V, V, V, V, P, L, P, P, V, P, P, C, C, C, C, C, P,
                C, V, V, P, V, C, V, V, C, C, C, V, C, C, C, C, V, V),
    "archers": (P, V, L, L, V, P, L, A, A, A, V, A, P, L, L),
    "battery": (F, F, T, F, A, F, F, F, F, F, F, A, A, A, T, F, F,
                R, T, F, T, F, F, A, T, R, F, F, F, F, F, F, F, F),
}


def panel():
    """Vary the guard's head count and weapons independently of the raider policy."""
    for party, troop in PARTIES.items():
        for share in (50, 75, 100):
            n = len(troop) * share // 100
            guns = 3 if n >= 10 else 2
            groups = dict(pikes=(P,)*n, horse=(s.KNIGHT,)*n,
                          mixed=((s.KNIGHT, P, L)*n)[:n],
                          cannon=(P,)*(n-guns) + (s.BASILISK,)*guns)
            for arm, guards in groups.items():
                age = 6 if party == "battery" or arm == "cannon" else 5
                for p, site, facing in [(1, 1843, 1), (2, 1982, -1)]:
                    yield s.Battle(f"{party}_{arm}_{share}", site, troop, guards + ("citizen",)*6,
                                   response="hunt", seat=p, facing=facing, start_epoch=age, raid=True)


def schedule(remote=False):
    cases = panel()
    if remote:
        # Keep the first encounter fixed. Give both versions the
        # same extra ground to withdraw across after contact.
        cases = (replace(b, retreat_tiles=18) for b in cases)
    return [b for original in cases for b in (original, replace(original, order="groups"))]


def withdrawal(lines, seat, size):
    """Distinguish an early break from the original raw strength test."""
    sent, fled, changed, back = [], [], [], []
    moves = Counter()
    roster = []
    dead = set()
    for line in lines:
        parts = line.removeprefix("debugstring ").partition(" |")[0].split()
        if len(parts) < 7 or parts[0] != "EE-AI" or parts[2] != f"p{seat}":
            continue
        ms = int(parts[1])
        fields = dict(x.split("=", 1) for x in parts[6:] if "=" in x)
        if parts[3:5] == ["cp", "unit.death"]:
            dead.add(int(fields["id"]))
        elif parts[4:7] == ["next.print", "classic_lua", "party.sent"]:
            roster.extend(int(n) for n in fields["members"].split(","))
        elif parts[4:6] == ["next.cmd", "move"] and fields.get("result") == "ok":
            alive = [n for n in roster if n not in dead]
            if alive and int(fields["n"]) == len(alive) and int(fields["first"]) == alive[0] and (
                    fields.get("ids") == game_log.selection_hash(alive)):
                moves[ms, len(alive)] += 1
        elif parts[4:7] == ["next.print", "group", "flee"]:
            fled.append(ms)
        elif parts[4:7] == ["next.print", "classic_lua", "raid.break"]:
            changed.append((ms, int(fields["left"])))
        elif parts[4:7] == ["next.print", "classic_lua", "army.raid"]:
            if "sent" in fields and parts[7] == "done":
                back.append(int(fields["back"]))
            elif "sent" in fields:
                sent.append(int(fields["sent"]))
    if (sent != [size] or len(roster) != size or len(set(roster)) != size
            or max(len(fled), len(changed), len(back)) > 1):
        raise ValueError("expected one raiding party")
    if fled and sum(count for (ms, _), count in moves.items() if ms == fled[0]) != 1:
        raise ValueError("missing or duplicate move for the surviving raiders")
    if changed:
        ms, n = changed[0]
        if fled != [ms] or moves[ms, n] != 1 or not 0 < n < size:
            raise ValueError("missing party withdrawal order")
    return dict(fled_ms=next(iter(fled), None), recalled_ms=changed[0][0] if changed else None,
                left=changed[0][1] if changed else None, at_disband=next(iter(back), None))


def validate_change(old, new, change, hold):
    if old["initial"] != new["initial"] or old["recalled_ms"] is not None:
        raise ValueError("incorrect reference or deployment")
    if hold:
        if new["fled_ms"] is not None or change != old["fled_ms"]:
            raise ValueError("the first changed order must be the omitted withdrawal")
    elif change != new["recalled_ms"]:
        raise ValueError("the first changed order must be the early recall")


def compare(root, remote=False, hold=False):
    cases = schedule(remote)
    actual = [s.Battle.read(row) for row in json.loads((root / "cases.json").read_text())]
    setup = json.loads((root / "setup.json").read_text())
    if actual != cases or setup["seconds"] != SECONDS:
        raise ValueError("unexpected raid schedule or time limit")
    code = "trial_groups.lua"
    if hashlib.sha256((root / code).read_bytes()).hexdigest() != setup["harness"][code]:
        raise ValueError("group controller changed")
    records = score.score(root, quiet=True)
    for i in range(0, len(cases), 2):
        orders = []
        for j in (i, i+1):
            b = cases[j]
            lines = (root / f"{j:05d}" / "trace").read_text().splitlines()
            orders.append(bombardment.activity(lines, b.seat)[0])
            records[j].update(withdrawal(lines, b.seat, len(b.attack)))
        old, new = records[i:i+2]
        change = bombardment.difference(*orders)
        try:
            validate_change(old, new, change, hold)
        except ValueError as exc:
            raise ValueError(f"raid {i+1} at {change}: {exc}") from exc
        old["changed"] = new["changed"] = change
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--score", type=Path)
    parser.add_argument("--hold", action="store_true", help="check a trial that removes only the raid strength retreat")
    parser.add_argument("--remote", action="store_true", help="send survivors 18 tiles beyond their starting line")
    args = parser.parse_args()
    if args.score:
        score.csv_file(args.out, compare(args.score, args.remote, args.hold))
    else:
        if args.hold:
            parser.error("--hold requires --score")
        args.out.write_text(json.dumps([g.record() for g in schedule(args.remote)]))


if __name__ == "__main__":
    main()
