"""List compiler-resolved uses of dyn GameWorld.inspect/update/prepare_update/draw_phase in a committed ee_sim library.

Run python -I tools/port/sim_owner_calls.py [REV] from the repository root.
Builds an isolated copy with temporary deprecation markers on those methods.
Counts source locations for the current target, including uses as function items.
Excludes imports and tests. Retired methods are listed only on revisions that still define them.
World.prepare_update uses an existing borrow and is separate from the old GameWorld.prepare_update.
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
RETIRED = {"prepare_update", "store.commit_phase", "tech.with_in", "tech.edit_in", "cp.select", "group.inspect", "group.update_world"}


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
        if header == "trait GroupHost {" and "trait GroupHost: super::group_host::GroupWorld {" in source:
            header = "trait GroupHost: super::group_host::GroupWorld {"
        if header == "trait RecordUpdate<Target = u64>: Sized {" and "trait RecordUpdate<Target = UnitHandle>" in source:
            header = "trait RecordUpdate<Target = UnitHandle>: Sized {"
        # An inherent impl can be split, e.g. the fixture and production
        # methods of dyn GameWorld. Match only those blocks, even when World
        # or a store declares a method with the same name between them.
        parts = ["", source]
        if header:
            parts = re.split(rf"({re.escape(header)}.*?^}})", source, flags=re.M | re.S)
            if len(parts) == 1:
                raise ValueError(f"expected {header} in {path}")
        for method in methods:
            label = f"{group}.{method}" if group else method
            if label in RETIRED and not any(re.search(rf"\bfn {method}\b", body) for body in parts[1::2]):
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
            count = 0
            for i in range(1, len(parts), 2):
                parts[i], found = re.subn(pattern, marker, parts[i])
                count += found
            # Some host methods have separate production and test declarations.
            # Cargo checks only the production library in this probe.
            expected = 2 if label in ("class.map_records", "complex.write_record") else 1
            if count != expected:
                raise ValueError(f"expected {expected} declarations of {label} in {path}, found {count}")
            labels.append(label)
        path.write_text("".join(parts), encoding="utf-8")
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


def unit_source(src, file):
    """Locate a probe in either the original units directory or a subject folder.

    A parent with implicit Rust submodules moves from name.rs to name/mod.rs
    so Rust continues to find the same children next to the parent.
    """
    if not file.startswith("units/") or (src / file).is_file():
        return file
    name = file.removeprefix("units/")
    directory = src / "units"
    paths = list(directory.glob(f"*/{name}"))
    if "/" not in name:
        paths.extend(directory.glob(f"*/{name.removesuffix('.rs')}/mod.rs"))
    if len(paths) > 1:
        raise ValueError(f"ambiguous unit probe {file}: {paths}")
    return paths[0].relative_to(src).as_posix() if paths else file


def probes_for(src, direct, boundaries):
    """Select the definitions present in the requested revision, before marking any of them."""
    hooks = (src / HOOKS).read_text(encoding="utf-8")
    probes = []
    if direct:
        methods = DIRECT[-1] if "fn draw_phase" in hooks else DIRECT[-1][:-1]
        probes.append((*DIRECT[:-1], methods))
    if not boundaries:
        return probes

    for file, header, group, methods in BOUNDARIES:
        file = unit_source(src, file)
        if file in ("units/cu_body/host.rs", "units/uc_body/host.rs") and not (src / file).is_file():
            file = unit_source(src, file.removesuffix("/host.rs") + ".rs")
        if group == "store" and "fn commit_at" in hooks and "fn commit_phase" not in hooks:
            methods = tuple("commit_at" if m == "commit_phase" else m for m in methods)
        if group == "clock":
            clock = (src / file).read_text(encoding="utf-8")
            if "fn saved(" not in clock and "fn saved_physics(" in clock:
                header = "impl crate::World {"
                methods = ("saved_physics", "published_physics", "standalone_daylight")
        if group == "player" and header is None:
            queries = unit_source(src, "units/player/queries.rs")
            if (src / queries).is_file():
                file = queries
        probes.append((file, header, group, methods))
    if "fn prepare_update<R, F: FnOnce(&mut Self)" in hooks:
        probes.append((HOOKS, "impl crate::World {", "world", ("prepare_update",)))
    transition = unit_source(src, "units/cu_transition.rs")
    if (src / transition).is_file():
        probes.append((transition, "trait UnitTransition {", "transition", ("run",)))
    if "fn charged_query" in (src / "ai/units_bind.rs").read_text(encoding="utf-8"):
        probes.append(("ai/units_bind.rs", "impl<'a> StateRef<'a> {", "lua", ("charged_query",)))
    return probes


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
        probes = probes_for(src, not args.boundaries, args.boundaries or args.all)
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
