"""TEST ONLY: the scripted scenario editor gate (EE-SIM.exe --editor-script; crates/ee_game/src/sim_driver/sed_steps.rs).

EE-SIM opens the scenario editor from the main menu as a person does, runs tools/sim_editor/script.txt (one editor
action per line: a blank and a random map, terrain, elevation and bulldozer paint, unit placement, selection,
rotation, deletion, moves, walls, gates, the trigger area's rectangle, a quick save, the trigger tab's condition and
effect controls, every effect type and action shown, stored and loaded back) and prints a digest of the world
after each group: the map's tiles and mesh, every unit, the selection, the paint area and the game's save chunks, and
the quick saved file's chunks. The gate passes when the output equals tools/sim_editor/expected.txt line for line.
The comparison keeps the original <CR> marker for trigger report line endings and one spelling of the hidden
effect label's negative NaN. The raw output stays in --out.
The physics never runs and the UI thread's clock is pinned while a step runs, so the output is the same on every run.

  python -I tools/sim_editor.py              # run and compare: PASS or the first differences
  python -I tools/sim_editor.py --update     # run and write expected.txt (a declared change of the editor's output)
  python -I tools/sim_editor.py --exe build/game/EE-SIM.exe --data DIR --out FILE

(The civilization builder's gate, --civbuilder, went with the builder's toolkit forms: they are model-backed,
crates/ee_game/src/civilization/civ_builder_model.rs, and its decisions are the Rust tests'.)
"""
import argparse
import contextlib
import difflib
import os
import pathlib
import subprocess
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
HERE = ROOT / "tools" / "sim_editor"
RUN_SECONDS = 900   # no run takes longer


@contextlib.contextmanager
def stage_lock(slot):
    """Hold the slot's stage: a second run would list the files this one saves, and delete the stage under it."""
    lock = ROOT / "build" / "sim_editor" / f"{slot}.lock"
    lock.parent.mkdir(parents=True, exist_ok=True)
    told = False
    while True:
        try:
            os.close(os.open(lock, os.O_CREAT | os.O_EXCL | os.O_WRONLY))
            break
        except FileExistsError:
            with contextlib.suppress(FileNotFoundError):
                if time.time() - lock.stat().st_mtime > RUN_SECONDS + 60:
                    lock.unlink()   # its run was killed
                    continue
            if not told:
                print(f"sim_editor: waiting for the run that holds {lock} (--slot NAME for a stage of its own)", flush=True)
                told = True
            time.sleep(1)
    try:
        yield
    finally:
        lock.unlink(missing_ok=True)


def digest_lines(output):
    """Canonicalize the two platform-dependent spellings in the raw EE-SIM digest."""
    lines = output.splitlines()
    report = False
    effect = False
    for i, line in enumerate(lines):
        if line.startswith("step "):
            command = line.split()[2:4]
            report = command[:1] == ["trigreport"]
            effect = command == ["ui", "e"]
        # ScenarioTriggers.txt uses text mode. sed_digest spells a CR before LF as <CR>.
        # Keep trailing spaces, embedded CRs, a missing LF and unrelated exports observable.
        elif report and line.startswith("  | ") and not line.endswith(("<CR>", "<no LF>")):
            lines[i] = line + "<CR>"
        elif effect and line == "  label12 mode=0 '-nan(ind)'":
            lines[i] = "  label12 mode=0 '-nan'"
    return lines


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter,
                                 epilog=__doc__.split("\n", 2)[2])
    ap.add_argument("--update", action="store_true", help="write the output to expected.txt")
    ap.add_argument("--script", type=pathlib.Path, default=HERE / "script.txt")
    ap.add_argument("--expected", type=pathlib.Path, default=HERE / "expected.txt")
    ap.add_argument("--out", type=pathlib.Path, help="default build/sim_editor/out.txt, out-SLOT.txt with --slot")
    ap.add_argument("--exe", help="EE-SIM.exe (tools/sim.py's default)")
    ap.add_argument("--data", default="open", help="the data tree (tools/sim.py --data)")
    ap.add_argument("--slot", help="the stage's name (one per concurrent run; default sim-editor)")
    a = ap.parse_args()
    a.out = a.out or ROOT / "build" / "sim_editor" / (f"out-{a.slot}.txt" if a.slot else "out.txt")
    a.slot = a.slot or "sim-editor"   # (a run deletes its stage at the end)
    a.out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [sys.executable, "-I", str(ROOT / "tools" / "sim.py"), "--data", a.data, "--slot", a.slot]
    if a.exe:
        cmd += ["--exe", a.exe]
    cmd += ["--", "--editor-script", str(a.script.resolve()), "--editor-out", str(a.out.resolve()),
            "--report", str(a.out.with_suffix(".json").resolve()), "--wall-timeout", "600"]
    with stage_lock(a.slot):
        a.out.unlink(missing_ok=True)
        code = subprocess.run(cmd, timeout=RUN_SECONDS).returncode
        if code != 0 or not a.out.exists():
            sys.exit(f"sim_editor: EE-SIM exited {code} (report {a.out.with_suffix('.json')})")
        got = digest_lines(a.out.read_text(encoding="utf-8"))
    if a.update:
        a.expected.write_text("\n".join(got) + "\n", encoding="utf-8", newline="\n")
        print(f"sim_editor: wrote {a.expected} ({len(got)} lines)")
        return
    want = digest_lines(a.expected.read_text(encoding="utf-8"))
    if got == want:
        print(f"sim_editor: PASS ({len(got)} lines)")
        return
    sys.stdout.reconfigure(errors="replace")   # the texts are UTF-8; a console may not take them
    for line in list(difflib.unified_diff(want, got, "expected", "got", lineterm="", n=1))[:60]:
        print(line)
    sys.exit("sim_editor: FAIL")


if __name__ == "__main__":
    main()
