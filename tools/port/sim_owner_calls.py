"""List compiler-resolved uses of dyn GameWorld.inspect/update/prepare_update/draw_phase in a committed ee_sim library.

Run python -I tools/port/sim_owner_calls.py [REV] from the repository root.
Builds an isolated copy with temporary deprecation markers on those methods.
Counts source locations for the current target, including uses as function items.
Excludes imports and tests. By default only reports dyn GameWorld.inspect/update/prepare_update/draw_phase.
--boundaries measures selected generic helpers and concrete stores separately.
--all measures both sets in a single build. Its direct count excludes helpers.
step.resolve reports already borrowed calls separately from step.for_owner.
These counts overlap across layers and must not be added to the direct total.
"""
import argparse
import collections
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import zipfile


# File, optional impl header, label, methods. Mark the definition to avoid
# counting unrelated methods of the same name or missing imported aliases.
HOOKS = "world/game_hooks.rs"
DIRECT = (HOOKS, "impl dyn GameWorld + '_ {", "", ("inspect", "update", "prepare_update", "draw_phase"))
BOUNDARIES = (
    ("units/tick_driver.rs", "impl<'a> TickDriver<'a> {", "tick", ("timer",)),
    ("units/physics_save.rs", "impl SessionClock {", "clock",
     ("saved", "snapshot", "standalone_daylight")),
    (HOOKS, "impl WorldStore {", "store", ("inspect", "update", "read_at", "write_at", "commit_phase")),
    (HOOKS, "impl WorldAccess {", "access", ("inspect", "update")),
    ("units/step.rs", None, "step", ()),
    ("units/pm.rs", None, "physics", ("write_cx",)),
    ("units/unit_queries.rs", "impl ActionQueries<'_> {", "action", ("step",)),
    ("units/pm.rs", "trait PmHost {", "physics", ("with_cx_mut",)),
    ("units/cu_body/host.rs", "trait CuHost: UnitProperties + UnitServices + UnitActions {",
     "complex", ("write_record", "write_records")),
    ("units/rec.rs", None, "rec", ("with_world_unit_in", "with_unit_in", "with_unit_and_class_in",
                                   "with_unit_class_in", "read")),
    ("world/outputs.rs", None, "media", ("submit",)),
    ("scenario/world_views.rs", None, "scenario", ("records", "edit", "edit_unit")),
    ("tech/store.rs", None, "tech", ("with_in", "edit_in")),
    ("cp/player_game.rs", None, "cp", ("select", "notify")),
    ("units/player.rs", None, "player", ("read",)),
    ("units/player.rs", "impl PlayerEdit<'_> {", "player", ("run",)),
    ("units/unit_queries.rs", None, "target", ("inspect_target_for",)),
    ("units/uu_cases.rs", None, "utility", ("read_records_in",)),
    ("units/goal_obj.rs", None, "goal", ("read_goal",)),
    ("units/uc_body/host.rs", "trait UcHost {", "class", ("map_records",)),
    ("combat/reads.rs", None, "stored", ("read_records",)),
    ("units/goal_obj.rs", "trait GoalMutation: Sized {", "goal", ("commit_for",)),
    ("units/cu_records.rs", "trait RecordQuery: Copy {", "query", ("live_in",)),
    ("units/dop_records.rs", "trait RecordUpdate<Target = u64>: Sized {", "record", ("commit_in",)),
    ("units/eu_more.rs", "trait UnitRecords {", "unit", ("records",)),
    ("units/group_obj.rs", "trait GroupHost {", "group", ("inspect", "update_world")),
    ("units/group_obj.rs", None, "group", ("apply_group_mutation",)),
    ("units/goal_spec.rs", None, "goal", ("make_from",)),
    ("ai/units_bind.rs", "impl<'a> StateRef<'a> {", "lua", ("with_mut", "scan")),
    ("cp/mod.rs", "trait Selection: Sized {", "selection", ("read_for",)),
)


# These declarations were deleted during the compiler trial. Probe older
# revisions too. A partial deletion or changed visibility must still fail.
RETIRED = {"tech.with_in", "tech.edit_in", "cp.select", "group.inspect", "group.update_world"}


def step_methods(source):
    # Probe both during migrations. A borrowed step cannot open the owner.
    methods = tuple(name for name in ("for_owner", "resolve")
                    if re.search(rf"\bfn {name}\b", source))
    if not methods:
        raise ValueError("missing UnitStep entry")
    return methods


def instrument(root, probes):
    labels = []
    for file, header, group, methods in probes:
        path = root / file
        source = path.read_text(encoding="utf-8")
        if group == "step":
            methods = step_methods(source)
        prefix, body, suffix = "", source, ""
        if header == "trait GroupHost {" and "trait GroupHost: super::group_host::GroupWorld {" in source:
            header = "trait GroupHost: super::group_host::GroupWorld {"
        if header:
            before, start, rest = source.partition(header)
            body, end, after = rest.partition("\n}")
            if not start or not end:
                raise ValueError(f"expected {header} in {path}")
            prefix, suffix = before + start, end + after
        for method in methods:
            label = f"{group}.{method}" if group else method
            if label in RETIRED and not re.search(rf"\bfn {method}\b", body):
                continue
            # Keep positions on the same lines as the original source.
            # Trait methods inherit visibility from their trait. Annotate
            # only the declaration, since impl annotations do not mark calls.
            visibility = "" if header and header.startswith("trait ") else r"pub(?:\([^)]*\))? "
            # A scoped impl can contain private phase boundaries too.
            if (header and header.startswith("impl")) or label in {"group.apply_group_mutation", "goal.make_from"}:
                visibility = rf"(?:{visibility})?"
            pattern = rf"(?m)^([ \t]*)({visibility}fn {method}\b)"
            marker = rf'\g<1>#[deprecated(note="ee-owner-{label}!")] \g<2>'
            body, count = re.subn(pattern, marker, body)
            # Some host methods have separate production and test declarations.
            # Cargo checks only the production library in this probe.
            expected = 2 if label in ("class.map_records", "complex.write_record") else 1
            if count != expected:
                raise ValueError(f"expected {expected} declarations of {label} in {path}, found {count}")
            labels.append(label)
        path.write_text(prefix + body + suffix, encoding="utf-8")
    return labels


def add_control(root, labels):
    # A successful build can replay cached diagnostics or suppress warnings.
    # Demand a marker unique to this probe before accepting any zero counts.
    import secrets
    token = "control_" + secrets.token_hex(8)
    with (root / "lib.rs").open("a", encoding="utf-8") as file:
        file.write(f'\n#[deprecated(note="ee-owner-{token}!")] const OWNER_CHECK: () = ();\n'
                   'const _: () = OWNER_CHECK;\n')
    return [*labels, token]


def checked_sites(messages, labels, control):
    sites = collect(messages, labels)
    if not any(site[-1] == control for site in sites):
        raise ValueError("missing compiler control diagnostic, owner counts unavailable")
    return [site for site in sites if site[-1] != control]


def collect(messages, labels):
    sites = set()
    for line in messages:
        item = json.loads(line)
        if item["reason"] != "compiler-message":
            continue
        msg = item["message"]
        if msg["level"] == "error":
            print(msg["rendered"], file=sys.stderr)
        if not msg["code"] or msg["code"]["code"] != "deprecated":
            continue
        for method in labels:
            if f"ee-owner-{method}!" in msg["message"]:
                for span in msg["spans"]:
                    if span["is_primary"]:
                        # Each wr! expansion makes a separate physics write.
                        # Rustc reports the same definition span for all of them.
                        if method == "physics.write_cx" and span.get("expansion"):
                            span = span["expansion"]["span"]
                        sites.add((span["file_name"], span["line_start"], span["column_start"], method))
    return sorted(sites)


def without_imports(root, sites):
    # Rustc warns both where a deprecated function is imported and where
    # the imported name is used. Keep the latter, including function items.
    imports = {}
    for site in sites:
        path, line, col, _ = site
        if path not in imports:
            source = (root / path).read_text(encoding="utf-8")
            ranges = []
            for match in re.finditer(r"(?m)^[ \t]*(?:pub(?:\([^)]*\))?\s+)?use\s+[^;]+;", source):
                start = source.count("\n", 0, match.start()) + 1
                end = start + match.group().count("\n")
                ranges.append((start, end, len(match.group().splitlines()[-1])))
            imports[path] = ranges
        if not any(a <= line < b or (line == b and col <= last) for a, b, last in imports[path]):
            yield site


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", nargs="?", default="HEAD")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--boundaries", action="store_true", help="list selected helper and store uses instead")
    mode.add_argument("--all", action="store_true", help="list both direct and helper sites in one build")
    args = parser.parse_args()
    rev = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                   args.revision + "^{commit}"], text=True).strip()
    common = subprocess.check_output(["git", "rev-parse", "--git-common-dir"], text=True).strip()
    toolchain = Path(os.environ.get("EE_TOOLCHAIN") or "toolchain")
    if not toolchain.is_dir():
        toolchain = Path(common).resolve().parent / "toolchain"
    Path("build").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="build", prefix="owner-calls-") as folder:
        root = Path(folder).resolve()
        archive = root / "sources.zip"
        subprocess.run(["git", "archive", "--format=zip", "-o", archive, rev, "crates", "Cargo.toml",
                        "Cargo.lock", ".cargo", "rust-toolchain.toml", "src", "data"], check=True)
        with zipfile.ZipFile(archive) as files:
            files.extractall(root)
        src = root / "crates/ee_sim/src"
        # Older snapshots predate the read-only exit from a prepared edit.
        probes = () if args.boundaries else (DIRECT,)
        if args.boundaries or args.all:
            probes += BOUNDARIES
        if "fn prepare_update" not in (src / HOOKS).read_text(encoding="utf-8"):
            probes = [(*scope, tuple("commit_at" if m == "commit_phase" else m
                                     for m in methods if m != "prepare_update"))
                      for *scope, methods in probes]
        if "fn draw_phase" not in (src / HOOKS).read_text(encoding="utf-8"):
            probes = [(*scope, tuple(m for m in methods if m != "draw_phase")) for *scope, methods in probes]
        if (args.boundaries or args.all) and (src / "units/cu_transition.rs").exists():
            probes = [*probes, ("units/cu_transition.rs", "trait UnitTransition {", "transition", ("run",))]
        if (args.boundaries or args.all) and "fn charged_query" in (src / "ai/units_bind.rs").read_text(encoding="utf-8"):
            probes = [*probes, ("ai/units_bind.rs", "impl<'a> StateRef<'a> {", "lua", ("charged_query",))]
        labels = instrument(src, probes)
        marked = add_control(root / "crates/ee_sim/src", labels)
        env = dict(os.environ, EE_TOOLCHAIN=str(toolchain.resolve()), CARGO_TARGET_DIR=str(root / "target"))
        check = subprocess.run(["cargo", "check", "--locked", "--lib", "-p", "ee_sim", "--message-format=json"],
                               cwd=root, env=env, stdout=subprocess.PIPE, text=True)
        if check.returncode:
            collect(check.stdout.splitlines(), marked)
            check.check_returncode()
        sites = checked_sites(check.stdout.splitlines(), marked, marked[-1])
        sites = list(without_imports(root, sites))
    counts = collections.Counter(row[-1] for row in sites)
    for path, line, col, method in sites:
        print(f"{path}:{line}:{col}: {method}")
    summary = [f"{key}={counts[key]}" for key in labels]
    if args.all:
        summary.append(f"direct={sum(counts[key] for key in DIRECT[-1])}")
    elif not args.boundaries:
        summary.append(f"total={len(sites)}")
    print(rev[:10], *summary, file=sys.stderr)


if __name__ == "__main__":
    main()
