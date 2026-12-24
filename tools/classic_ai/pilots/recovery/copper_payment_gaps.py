"""Reconcile metal balances on the last spending report before either side pays for an age."""
import argparse
from collections import Counter
import csv
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_spending as budget
import matched_spending as ledger

LOG = budget.losses.LOG
METALS = {"5": ("gold", "g"), "6": ("iron", "i")}


def balances(lines, seat, cutoff):
    """Count receipts in log order. A deposit after the report can share its timestamp."""
    totals = Counter()
    last = 0
    result = None
    for line in lines:
        if f" p{seat} " not in line or not line.startswith("EE-AI "):
            continue
        _, ms, _, body = line.split(" ", 3)
        ms = int(ms)
        if ms > cutoff:
            break
        if body.startswith("- deposit "):
            data = LOG.kv(body)
            if data["res"] in METALS:
                totals[METALS[data["res"]][0]+"_delivered"] += int(data["amount"])
        elif body.startswith("cp spend "):
            if not 0 < ms-last <= 32000:
                raise ValueError("incomplete spending clock")
            last = ms
            values = ledger.hospital.SPEND.findall(body.partition(" |")[0])
            if tuple(k for k, _ in values) != ledger.KINDS:
                raise ValueError("incomplete spending receipt")
            for kind, vector in values:
                for key, cost in zip(("gold", "iron"), LOG.five(vector)[3:], strict=True):
                    totals[key+"_"+("soldiers" if kind == "soldiers" else "other")] += cost
            result = dict(at_ms=last)
            for k, name in METALS.values():
                for label in ("delivered", "soldiers", "other"):
                    result[k+"_"+label] = totals[k+"_"+label]
                result[k+"_stock"] = int(LOG.kv(body)[name])
                # Opening resources and credits outside these receipts.
                result[k+"_residual"] = (result[k+"_stock"] - totals[k+"_delivered"]
                                         + totals[k+"_soldiers"] + totals[k+"_other"])
    if not result or cutoff-last > 32000:
        raise ValueError("missing final spending report")
    return result


def compare(bank, folder, arm):
    def read(name):
        with (folder/(name+".csv")).open() as f:
            return list(csv.DictReader(f))
    def key(r):
        return tuple(int(r[k]) for k in ("seed", "seat", "offset"))
    payments = {(key(r), r["policy"], r["age"]): int(r["first_paid_ms"] or 0) for r in read("bills")}
    pairs = {(key(r), r["policy"]): r for r in read("games")}
    for (k, policy), trial in pairs.items():
        age = trial.get("check_age")
        if policy != arm or not age:
            continue
        original = pairs[k, "home"]
        stop = int(trial["before_payment_ms"])
        a, b = [payments[k, p, age] for p in ("home", arm)]
        if stop >= min(t for t in (a, b) if t):
            raise ValueError("post-payment comparison")
        def history(row):
            path = budget.panel.folder_for(bank, row)
            return balances(LOG.path_lines(path/"game.log"), k[1], stop)
        control, change = history(original), history(trial)
        if control["at_ms"] != change["at_ms"]:
            raise ValueError("different spending clocks")
        output = dict(seed=k[0], seat=k[1], offset=k[2], policy=arm, age=age, reference_ms=a or None,
                      trial_ms=b or None, delay_ms=b-a if a and b else None,
                      sample_ms=stop, at_ms=control["at_ms"])
        for metal in ("gold", "iron"):
            output["short_"+metal] = trial["short_"+metal]
            name = "crew_"+metal
            output[name] = int(trial[name])-int(original[name])
        for field in control:
            if field != "at_ms":
                output[field] = change[field] - control[field]
        yield output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--study", action="append", required=True, nargs=3, metavar=("BANK", "FOLDER", "ARM"))
    args = parser.parse_args()
    records = [r for root, folder, arm in args.study for r in compare(Path(root), Path(folder), arm)]
    budget.panel.write(args.output, records, ["seed", "seat", "offset", "policy", "age"])
