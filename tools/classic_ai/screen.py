"""Paired Classic trials from Copper or a verified later decision in the same played opening."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import shutil
import sys
import tempfile
import threading
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper
import pair
import pilot_metrics
import tech_audit
import scorecard
import sim
import sim_oracle
from overnight import report


def window_end(seed, start, minutes, seconds):
    cap = (start + 999) // 1000 + minutes * 60
    if cap > seconds:
        raise ValueError(f"{seed} needs a bank of at least {cap} seconds for this window")
    return cap


def selection(bank, verified, seeds, minutes, seconds):
    """The bank limit is absolute. The requested exposure starts at each first Copper."""
    rows = {r["seed"]: r for r in bank}
    controls = {v["seed"]: v for v in verified}
    if len(rows) != len(bank) or len(controls) != len(verified):
        raise ValueError("duplicate seeds in the bank or controls")
    if not seeds or len(set(seeds)) != len(seeds) or minutes <= 0:
        raise ValueError("supply distinct seeds and a positive number of minutes")
    selected = []
    for seed in seeds:
        row, v = rows.get(seed), controls.get(seed)
        if not row or row["copper_ms"] is None or not v or v["candidate"] is not None or not v["verified_ticks"]:
            raise ValueError(f"missing verified Copper save for {seed}")
        if (row["sha256"], row["copper_ms"]) != (v["sha256"], v["start_ms"]):
            raise ValueError(f"wrong control for {seed}")
        cap = window_end(seed, row["copper_ms"], minutes, seconds)
        selected.append(dict(row, cap=cap, ticks=v["verified_ticks"]))
    return selected


def complete_ticks(folder, end):
    ticks = sim_oracle.tick_lines(folder / "ticks")
    if not ticks or sim_oracle.tick_gap(folder, ticks) or ticks[-1][1].get("ms") != str(end):
        raise ValueError(f"incomplete replay in {folder}")
    return ticks


def check_prefix(original, short, expected, end, *, after=None):
    """A control must reproduce every tick after its checkpoint, starting at the very next one."""
    full = sim_oracle.tick_lines(original / "ticks")
    prefix = complete_ticks(short, end)
    if len(full) != expected or sim_oracle.tick_gap(original, full):
        raise ValueError(f"incomplete verified replay in {original}")
    if after is not None:
        # The second load resets the session input counter. Use the save/load oracle
        # and require the *expected* starting tick to prevent a shifted comparison.
        index = next((i + 1 for i, (_, f) in enumerate(full) if f["ms"] == str(after)), None)
        if index is None:
            raise ValueError(f"missing checkpoint tick in {original}")
        comparison = sim_oracle.load_difference(full[:index + len(prefix)], prefix)
        if comparison != ("ok", (index, len(prefix))):
            detail = str(comparison)
            if comparison[0] == "differs":
                _, offset, fields = comparison[1]
                detail = f"at {prefix[offset][1]['ms']} ms after {offset} matched ticks in {fields}"
            raise ValueError(f"resumed control differs from verified replay in {short} {detail}")
        with (original / "trace").open("rb") as a, (short / "trace").open("rb") as b:
            orders = [s for s in accepted_orders(a) if after < int(s.split()[2]) <= end]
            if orders != accepted_orders(b):
                raise ValueError(f"resumed control changed accepted orders in {short}")
    elif prefix != full[:len(prefix)]:
        raise ValueError(f"short control differs from verified replay in {short}")
    return len(prefix)


def before_bronze(game, ticks):
    # Save before the first Bronze decision. Saving at epoch_ms can miss the
    # order made in the same communication tick as the epoch transition.
    first = min((p["bronze_ms"] for p in game["players"].values() if p["bronze_ms"]), default=None)
    for i, (_, fields) in enumerate(ticks):
        if i and int(fields["ms"]) == first:
            return int(ticks[i - 1][1]["ms"])
    raise ValueError(f"no verified tick before first Bronze for {game['seed']}")


def before_minute(seed, ticks, minute):
    """Take the immediately preceding communications tick, never a future decision."""
    if minute <= 0:
        raise ValueError("supply a positive game minute")
    for i, (_, fields) in enumerate(ticks):
        if int(fields["ms"]) >= minute * 60000:
            if i:
                return int(ticks[i - 1][1]["ms"])
            break
    raise ValueError(f"no verified tick before minute {minute} for {seed}")


def phase(args):
    if args.from_bronze:
        return "bronze"
    if args.from_minute is not None:
        return f"at{args.from_minute}"
    return ""


def checkpoint(args, row, stage):
    """Play unchanged Classic from Copper once. Preserve both saved Lua states."""
    seed, start = row["seed"], row["checkpoint_ms"]
    original = args.root / str(seed)
    folder = args.root / phase(args) / str(seed)
    folder.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder.parent) as tmp:
        cached = folder.exists()
        out = folder if cached else Path(tmp) / str(seed)
        if cached:
            data = copper.read_result(out)
        else:
            data = copper.play(args, seed, out, args.root / "control", start // 1000 + 8,
                               original / "copper.sav", stage=stage(), save_at=start)
        copper.check_load(original, out, row["copper_ms"])
        check_prefix(args.root / "verified" / str(seed), out, row["ticks"], data["game_ms"])
        if f"SAVE 0 requested at game ms {start} " not in (out / "log").read_text():
            raise ValueError(f"missed {phase(args)} checkpoint for {seed}")
        info = dict(seed=seed, parent=row["sha256"], start_ms=start, sha256=copper.digest(out / "checkpoint.sav"))
        if cached:
            if json.loads((out / "checkpoint.json").read_text()) != info:
                raise ValueError(f"changed {phase(args)} checkpoint for {seed}")
        else:
            copper.write(out / "checkpoint.json", info)
            out.rename(folder)
    print(f"{phase(args)} checkpoint {seed} at {start} ms {'reused' if cached else 'created'}", flush=True)
    return dict(row, sha256=info["sha256"])


def candidates(specs):
    paths = {}
    for spec in specs:
        name, sep, path = spec.partition("=")
        if (not sep or not re.fullmatch(r"[A-Za-z0-9_-]+", name) or name == "verified"
                or name in paths or not path):
            raise ValueError(f"expected a unique NAME=DIR, got {spec!r}")
        paths[name] = Path(path)
    return paths


def check_bank(args):
    config = json.loads((args.root / "config.json").read_text())
    bank = json.loads((args.root / "bank.json").read_text())
    if config != copper.configuration(args.exe, args.data, config["seconds"], [row["seed"] for row in bank],
                                      incumbent=args.incumbent):
        raise ValueError("bank settings, executable or checkout changed")
    verified = json.loads((args.root / "verified/results.json").read_text())
    seeds = args.seeds or config["seeds"][:2]
    rows = selection(bank, verified, seeds, args.minutes, config["seconds"])
    control = {v["seed"]: v for v in verified}
    for row in rows:
        seed = row["seed"]
        if copper.digest(args.root / str(seed) / "copper.sav") != row["sha256"]:
            raise ValueError(f"checkpoint changed for {seed}")
        if phase(args):
            if control[seed].get("uninterrupted_drift"):
                raise ValueError(f"unverified continuation from Copper for {seed}")
            ticks = sim_oracle.tick_lines(args.root / "verified" / str(seed) / "ticks")
            row["checkpoint_ms"] = (before_bronze(control[seed], ticks) if args.from_bronze
                                    else before_minute(seed, ticks, args.from_minute))
            row["cap"] = window_end(seed, row["checkpoint_ms"], args.minutes, config["seconds"])
    return rows


def extension(base, key, minutes, names):
    """Reuse a completed window only for the same bank, duration and exact scripts."""
    prefix = base.name.partition(f"{minutes}m-")[0]
    if not re.fullmatch(rf"{re.escape(prefix)}{minutes}m-\d+(?:-\d+)*", key) or key == base.name:
        raise ValueError("--extend needs another window in this bank with the same duration")
    previous = base.parent / key
    if not (previous / "verified/results.json").is_file():
        raise ValueError(f"missing completed controls in {previous}")
    for name in names:
        if not (previous / name).exists():
            continue
        if not (previous / name / "results.json").is_file():
            raise ValueError(f"unfinished policy in {previous / name}")
        for seat in copper.SEATS:
            path = Path(name) / f"p{seat}" / "sources.json"
            if (previous / path).read_bytes() != (base / path).read_bytes():
                raise ValueError(f"changed scripts for {name}, use a fresh name")
    return previous


def replay(args, base, job, stage, previous=()):
    row, policy, seat = job
    seed = row["seed"]
    after = row.get("checkpoint_ms")
    start = after if after is not None else row["copper_ms"]
    source = (args.root / phase(args) if after is not None else args.root) / str(seed)
    save = source / ("checkpoint.sav" if after is not None else "copper.sav")
    out = base / policy / (f"{seed}-p{seat}" if seat else str(seed))
    scripts = base / policy / f"p{seat}" if seat else args.root / "control"
    if not out.exists():
        for prior in previous:
            saved = prior / policy / out.name
            if (saved / "score.json").is_file():
                shutil.copytree(saved, out)
                break
    cached = (out / "score.json").is_file()
    if cached:
        result = copper.read_result(out)
    else:
        result = copper.play(args, seed, out, scripts, row["cap"], save, stage=stage())
    copper.check_load(source, out, start)
    if result["outcome"] == "time-cap":
        if not 0 <= result["game_ms"] - row["cap"] * 1000 < 1000:
            raise ValueError(f"unexpected cap in {out}")
    elif result["outcome"] != "game-end":
        raise ValueError(f"unexpected game outcome in {out}")
    if seat:
        complete_ticks(out, result["game_ms"])
        ticks = None
    else:
        ticks = check_prefix(args.root / "verified" / str(seed), out, row["ticks"], result["game_ms"], after=after)
    players = copper.measures(result, out / "trace", start)
    game = dict(seed=seed, candidate=seat, start_ms=start, end_ms=result["game_ms"],
                verified_ticks=ticks, sha256=row["sha256"], players={str(p): v for p, v in players.items()})
    if cached:
        if json.loads((out / "score.json").read_text()) != game:
            raise ValueError(f"inconsistent cached score in {out}")
    else:
        copper.write(out / "score.json", game)
    mode = "reused" if cached else "played"
    checked = f" {ticks} ticks" if ticks else ""
    sys.stdout.write(f"{policy} {out.name} {result['outcome']}{checked} {mode}\n")
    sys.stdout.flush()
    return game


def accepted_orders(lines):
    """Compare times and commands from both players, omitting the stock snapshot."""
    return [line.partition(b" | ")[0].rstrip() for line in lines
            if b" next.cmd " in line and b" result=ok " in line]


def matched_samples(reports, start, end):
    """Keep the latest shared sample per minute, including a simultaneous time cap."""
    series = [{s["game_ms"]: s for s in r["samples"] if start < s["game_ms"] <= end} for r in reports]
    shared = set.intersection(*(set(s) for s in series))
    if not shared:
        raise ValueError("no common sample in matched window")
    times = {ms // 60000: ms for ms in sorted(shared)}
    return [[s[ms] for ms in times.values()] for s in series]


def paired_report(base, name, *, bank=None):
    folders = [base / "verified", base / name]
    prices = scorecard.exchange.prices()
    tree = tech_audit.read_tree()
    if bank is None:
        bank = base if (base / "config.json").exists() else base.parent.parent
    config = json.loads((bank / "config.json").read_text())
    switches = config.get("switches", {}).get("EE_AI_EXP", "")
    deposits = all("deposits" in re.split("[,+]", group) for group in switches.split("/"))
    rows = []
    same_ticks = same_orders = 0
    for seed, seat, games, end in scorecard.exchange.matched(folders):
        control, trial = base / "verified" / str(seed), base / name / f"{seed}-p{seat}"
        same_ticks += (control / "ticks").read_bytes() == (trial / "ticks").read_bytes()
        with (control / "trace").open("rb") as a, (trial / "trace").open("rb") as b:
            same_orders += accepted_orders(a) == accepted_orders(b)
        reports = [json.loads((d / "report.json").read_text()) for d in (control, trial)]
        snapshots = matched_samples(reports, games[0]["start_ms"], end)
        for folder, directory, game, data, samples in zip(folders, (control, trial), games, reports, snapshots):
            row = scorecard.position(folder, directory.name, game, seat, end, prices, samples=samples)
            epochs = data["epoch_ms"][str(seat)]
            row["dark_ms"] = epochs[4] if len(epochs) > 4 else 0
            own = pilot_metrics.own_copper(epochs, game["start_ms"])
            with (directory / "trace").open(errors="replace") as stream:
                row.update(pilot_metrics.inspect(stream, seat, game["start_ms"], end, tree, deposits, own))
            if game["candidate"] is None:
                baseline = row["net_advantage"]
            row["change_vs_control"] = row["net_advantage"] - baseline
            rows.append(row)
    summary = report.summarize(rows)
    times = [b["dark_ms"] - a["dark_ms"] for a, b in zip(rows[::2], rows[1::2]) if a["dark_ms"] and b["dark_ms"]]
    summary.update(dark_control=sum(bool(r["dark_ms"]) for r in rows[::2]),
                   dark=sum(bool(r["dark_ms"]) for r in rows[1::2]), paired_dark=len(times),
                   dark_seconds_diff=round(sum(times) / (1000 * len(times)), 1) if times else "")
    summary.update(identical_tick_traces=same_ticks, identical_accepted_orders=same_orders)
    for key in pilot_metrics.MEASURES + (pilot_metrics.DEPOSITS if deposits else ()):
        summary[key + "_control"] = sum(r[key] for r in rows[::2])
        summary[key] = sum(r[key] for r in rows[1::2])
    report.write(base / name / "positions.csv", rows)
    report.write(base / name / "summary.csv", [summary])
    print(name, " ".join(f"{k}={summary[k]}" for k in (
        "positions", "changed", "wins", "losses", "caps", "bronze", "paired_bronze", "bronze_seconds_diff",
        "lost_citizens_diff", "income_diff", "strength_diff", "net_advantage_diff")), flush=True)


def screen(args):
    start = time.monotonic()
    trials = candidates(args.candidate)
    rows = check_bank(args)
    key = f"{args.minutes}m-" + "-".join(str(r["seed"]) for r in rows)
    if phase(args):
        key = f"{phase(args)}-{key}"
    base = args.root / "screen" / key
    print(base, flush=True)
    (base / "verified").mkdir(parents=True, exist_ok=True)
    for name in trials:
        if (base / name).exists():
            raise ValueError(f"choose a fresh candidate name, {base / name} already exists")
    previous = [extension(base, source, args.minutes, ()) for source in args.extend]
    for prior in previous:
        print("Reusing matching games from", prior, flush=True)
    # One writable data tree per worker, even when both seats of a seed run simultaneously.
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    local = threading.local()
    tree = sim.data_tree(args.data)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="screen-") as pool_root:
        def stage():
            if not hasattr(local, "path"):
                local.path = sim.stage_tree(tree, Path(pool_root) / threading.current_thread().name)
            return local.path

        results = {"verified": [], **{name: [] for name in trials}}
        with ThreadPoolExecutor(args.jobs) as pool:
            def run(jobs):
                games = pool.map(lambda job: replay(args, base, job, stage, previous), jobs)
                for (_, name, _), game in zip(jobs, games):
                    results[name].append(game)

            if phase(args):
                rows = list(pool.map(lambda r: checkpoint(args, r, stage), rows))
            jobs = [(r, "verified", None) for r in rows]
            if phase(args):
                # Decline a drifting second load before starting any candidate.
                run(jobs)
                jobs.clear()
            for name, path in trials.items():
                for seat, engine in zip(copper.SEATS, copper.duel.ENGINES):
                    pair.prepare(base / name / f"p{seat}", path, engine, common=args.incumbent)
            for prior in previous:
                extension(base, prior.name, args.minutes, trials)
            jobs.extend((r, name, seat) for r in rows for seat in copper.SEATS for name in trials)
            run(jobs)
    for name, games in results.items():
        copper.write(base / name / "results.json", games)
    for name in trials:
        paired_report(base, name)
    print(f"Screen completed in {time.monotonic() - start:.1f}s", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="verified copper.py bank")
    policy = parser.add_mutually_exclusive_group(required=True)
    policy.add_argument("--candidate", action="append", default=[], metavar="NAME=DIR",
                        help="replacement Lua modules, repeat for concurrent policies")
    policy.add_argument("--controls-only", action="store_true", help="prepare and verify controls for later trials")
    parser.add_argument("--exe", type=Path, default=Path("build/rust/release/ee-sim"))
    parser.add_argument("--data", default="build/data-root")
    parser.add_argument("--incumbent", type=Path, help="optional replacement baseline used by copper.py")
    parser.add_argument("--minutes", type=int, default=20, help="minutes from the checkpoint (default 20)")
    start = parser.add_mutually_exclusive_group()
    start.add_argument("--from-bronze", action="store_true",
                       help="start one tick before first Bronze, only for policies unchanged until Bronze")
    start.add_argument("--from-minute", type=int, metavar="N",
                       help="branch just before game minute N to test a decision from that point")
    parser.add_argument("--seeds", type=int, nargs="+", help="default to the first two verified seeds")
    parser.add_argument("--extend", action="append", default=[], metavar="WINDOW",
                        help="reuse games at the same duration, e.g. 45m-54-57, repeat for other sources")
    parser.add_argument("--jobs", type=int, default=16)
    args = parser.parse_args()
    if args.jobs <= 0:
        parser.error("--jobs must be positive")
    args.root, args.exe = args.root.resolve(), args.exe.resolve()
    try:
        screen(args)
    except ValueError as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
