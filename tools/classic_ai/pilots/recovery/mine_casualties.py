"""Check whether a lost metal worker had just been dispatched, had delivered, and had local defenders."""
import argparse
import csv
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1])]
import local_bank
from stone_profile import MINERALS

game_log = local_bank.duel.game_log


def history(lines, seat):
    """Use the last accepted solo gather before the first hit, when the game recorded the job."""
    orders, lost_at = {}, {}
    sample = None
    for line in lines:
        if line.startswith("EE-GAME ") and f" p{seat} sample " in line:
            fields = game_log.kv(line)
            sample = int(line.split()[1]), int(fields["army"]), int(fields["citizens"]) - int(fields["boats"])
            continue
        if f" p{seat} " not in line or not (event := local_bank.TRACE.match(line)):
            continue
        ms, body = int(event[1]), event[3].partition(" |")[0]
        if body.startswith("next next.cmd gather "):
            order = game_log.kv(body)
            if order["result"] == "ok" and order["n"] == "1":
                site = int(order["a"])
                orders.setdefault(int(order["first"]), []).append(
                    dict(order_ms=ms, site=site, previous_loss_ms=lost_at.get(site), gold=0, iron=0))
        elif body.startswith("- deposit "):
            deposit = game_log.kv(body)
            name = MINERALS.get(int(deposit["res"]))
            jobs = orders.get(int(deposit["unit"]))
            if name and jobs:
                jobs[-1][name] += int(deposit["amount"])
        elif body.startswith("next next.death unit=citizen "):
            d = game_log.kv(body)
            worker = int(d["id"])
            jobs = orders.pop(worker, ())
            if (not d["killer"].startswith(f"{3-seat}:") or game_log.off_map_citizen(body + " ")
                    or d["doing"] not in ("iron", "gold")):
                continue
            if sample is None or not 0 <= ms - sample[0] < 31_000:
                raise ValueError(f"missing recent army count at {ms}")
            # An injured miner may have been sent to a tree by the time he died.
            hit = ms - max(0, int(d["hit"]))
            job = next((j for j in reversed(jobs) if j["order_ms"] < hit), None)
            if job:
                lost_at[job["site"]] = ms
            age = ms - job["order_ms"] if job else None
            previous = job["previous_loss_ms"] if job else None
            since = job["order_ms"] - previous if previous is not None else None
            if (age is not None and age < 0) or (since is not None and since < 0):
                raise ValueError("out-of-order jobs")
            yield dict(at_ms=ms, worker=worker, epoch=d["epoch"], doing=d["doing"], now=d["now"],
                       x=d["x"], y=d["y"], town_distance=d["d"], killer=d["killer"], hit_ms=d["hit"],
                       guards=d["own"], tower=d["tower"], guard=d["guard"], sample_ms=sample[0],
                       army=sample[1], workers=sample[2], site=job["site"] if job else None,
                       order_age_ms=age, loss_to_order_ms=since, gold=job["gold"] if job else None,
                       iron=job["iron"] if job else None)


def replacements(lines, seat, deaths):
    """Follow accepted gather orders after a death on that site for up to ten minutes."""
    events = {(d["at_ms"], d["worker"]): d for d in deaths if d["site"] is not None}
    rows, open_jobs, last_loss, last_job = [], {}, {}, {}
    end = 0
    for line in lines:
        if line.startswith("EE-GAME ") and f" p{seat} sample " in line:
            end = int(line.split()[1])
            continue
        if f" p{seat} " not in line or not (event := local_bank.TRACE.match(line)):
            continue
        ms, body = int(event[1]), event[3].partition(" |")[0]
        end = max(ms, end)
        if body.startswith("next next.cmd gather "):
            order = game_log.kv(body)
            if order["result"] != "ok" or order["n"] != "1":
                continue
            worker, site = int(order["first"]), int(order["a"])
            same = last_job.get(worker) == site
            last_job[worker] = site
            if same and worker in open_jobs:
                continue
            job = open_jobs.pop(worker, None)
            if job and ms - job["ordered_ms"] < 600_000:
                job.update(reason="other job", duration=ms - job["ordered_ms"])
            loss = last_loss.get(site)
            if not loss or not 0 < ms - loss["at_ms"] <= 600_000:
                continue
            job = dict(site=site, kind=loss["doing"], loss_ms=loss["at_ms"], loss_worker=loss["worker"],
                       loss_distance=loss["town_distance"], loss_epoch=loss["epoch"], ordered_ms=ms,
                       wait=ms - loss["at_ms"], worker=worker, renewal=int(same), first_ms=None, delivered=0,
                       reason="window", duration=600_000)
            open_jobs[worker] = job
            rows.append(job)
        elif body.startswith("- deposit "):
            d = game_log.kv(body)
            job = open_jobs.get(int(d["unit"]))
            if (job and ms - job["ordered_ms"] < 600_000 and MINERALS.get(int(d["res"])) == job["kind"]
                    and int(d["amount"]) > 0):
                job["delivered"] += int(d["amount"])
                if job["first_ms"] is None:
                    job["first_ms"] = ms - job["ordered_ms"]
        elif body.startswith("next next.death unit=citizen "):
            d = game_log.kv(body)
            worker = int(d["id"])
            job = open_jobs.pop(worker, None)
            last_job.pop(worker, None)
            if job and ms - job["ordered_ms"] < 600_000:
                enemy = d["killer"].startswith(f"{3-seat}:") and not game_log.off_map_citizen(body + " ")
                job.update(reason="killed" if enemy else "other death", duration=ms - job["ordered_ms"])
            loss = events.pop((ms, worker), None)
            if loss:
                last_loss[loss["site"]] = loss
    if events:
        raise ValueError("could not find the recorded deaths")
    for row in rows:
        if row["reason"] == "window" and end - row["ordered_ms"] < 600_000:
            row.update(reason="cutoff", duration=end - row["ordered_ms"])
        yield row


def verify_ledger(lines, seat, deaths, trips):
    """Locate the reassignment and verify the site inference against the optional ledger replay."""
    sites, orders, stops = {}, {}, {}
    for line in lines:
        if f" p{seat} next next.print classic_lua " not in line:
            continue
        if " job.start " not in line and " mineral.end " not in line:
            continue
        d = game_log.kv(line)
        worker, site, ms = int(d["worker"]), int(d["site"]), int(line.split()[1])
        if " job.start " in line:
            if sites.setdefault(site, d["kind"]) != d["kind"]:
                raise ValueError("inconsistent site")
            orders[worker, ms] = d, stops.get(worker)
        else:
            stops[worker] = ms, d
    if any(sites.get(d["site"]) != d["doing"] for d in deaths):
        raise ValueError("death assigned to wrong resource")
    for trip in trips:
        if trip["renewal"] or trip["reason"] != "other job" or trip["delivered"] != 0:
            continue
        moved = trip["ordered_ms"] + trip["duration"]
        event = orders.get((trip["worker"], moved))
        if event is None:
            raise ValueError(f"missing reassignment at {moved}")
        order, stop = event
        if int(order["site"]) == trip["site"]:
            raise ValueError("same site")
        row = dict(trip, next_site=order["site"], next_kind=order["kind"], stored_wood=order["w"],
                   release_ms=None, crew=None, target=None, action=None)
        if stop and stop[0] >= trip["ordered_ms"] and int(stop[1]["site"]) == trip["site"]:
            row.update(release_ms=moved-stop[0], crew=stop[1]["crew"], target=stop[1]["target"],
                       action=stop[1]["doing"])
        yield row


def write(path, rows):
    with path.open("x", newline="") as stream:
        w = csv.DictWriter(stream, fieldnames=rows[0], lineterminator="\n")
        w.writeheader()
        w.writerows(rows)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("policy")
    p.add_argument("seeds", nargs="+", type=int)
    p.add_argument("--returns", type=Path, help="follow orders to the same site after a loss")
    p.add_argument("--ledger", help="policy replay with job.start and mineral.end, requires --transfers")
    p.add_argument("--transfers", type=Path)
    args = p.parse_args()
    if bool(args.ledger) != bool(args.transfers):
        p.error("supply --ledger and --transfers together")
    if len(set(args.seeds)) != len(args.seeds):
        p.error("use each seed once")
    rows, returns, transfers = [], [], []
    for seed in args.seeds:
        seat = 1 + seed % 2
        folder = args.root / str(seed) / f"{seat}-{args.policy}"
        if not (folder / "economy.json").is_file():
            raise ValueError(f"no completed run in {folder}")
        path = folder / "game.log"
        meta = dict(seed=seed, seat=seat, policy=args.policy)
        losses = list(history(game_log.path_lines(path), seat))
        rows.extend(meta | d for d in losses)
        if args.returns or args.ledger:
            trips = list(replacements(game_log.path_lines(path), seat, losses))
            returns.extend(meta | d for d in trips)
            if args.ledger:
                other = folder.with_name(f"{seat}-{args.ledger}")
                ticks = (folder / "ticks").read_bytes()
                if not ticks or ticks != (other / "ticks").read_bytes():
                    raise ValueError(f"replay mismatch at {seed}")
                ledger = game_log.path_lines(other / "game.log")
                transfers.extend(meta | d for d in verify_ledger(ledger, seat, losses, trips))
    if args.transfers and not transfers:
        p.error("no transfers")
    if not rows or (args.returns and not returns):
        p.error("no matching deaths or returns")
    write(args.output, rows)
    if args.returns:
        write(args.returns, returns)
    if args.transfers:
        write(args.transfers, transfers)


if __name__ == "__main__":
    main()
