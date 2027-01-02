"""Exercise the game nine dock rally through real production and ship movement."""
import argparse
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import path_bench
import sim

# Only the buildings are fixtures. All twelve galleys pay their normal cost,
# train, launch and inherit a single rally point without a formation order.
SCRIPT = """
local M = {}
function M.init()
    ai.reflex{militia=false, danger=false}
end
function M.step(view, memory)
    if view.player ~= 1 or memory.ordered then return {} end
    if not memory.spawned then
        for _, at in ipairs({{69,53}, {57,36}, {61,36}, {64,38}}) do
            assert(ai.test_spawn("b_dock", at[1], at[2], 1))
        end
        memory.spawned = true
    else
        local docks = ai.units{type="b_dock"}
        assert(#docks == 4)
        assert(ai.rally(docks, 67, 63) == "ok")
        for _, dock in ipairs(docks) do
            assert(ai.train(dock, "s05_byzantine_galley", 3) == "ok")
        end
        memory.ordered = true
    end
    return {}
end
return M
"""


def check(trace):
    slots, idle = {}, {}
    for ms, frame in path_bench.frames(trace):
        for uid, row in frame.items():
            if row[2] == "ended" and uid in slots and path_bench.successor(row) == "Idle":
                idle[uid] = tuple(map(float, row[:2]))
            elif row[5:7] == ["sea", "1"]:
                slots.setdefault(uid, tuple(map(float, row[3:5])))
                idle.pop(uid, None)
    spacing = min((math.dist(a, b) for i, a in idle.items() for j, b in idle.items() if i < j), default=0)
    error = max((math.dist(slot, idle[i]) for i, slot in slots.items() if i in idle), default=math.inf)
    unique = len(set(slots.values()))
    print(f"{ms / 1000:.0f}s, distinct berths {unique}, {len(idle)}/{len(slots)} idle, "
          f"minimum spacing {spacing:.3f}, largest slot error {error:.3f}")
    if ms < 360000 or len(slots) != 12 or len(idle) != 12 or unique != 12:
        raise SystemExit("The docks did not deliver twelve ships to separate berths.")
    if spacing < 1.5 or error > 0.25 or any(math.dist(at, (67.5, 63.5)) > 7 for at in idle.values()):
        raise SystemExit("The galleys overlap or missed their berths.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, default=sim.DEFAULT_EXE)
    parser.add_argument("--data", default="open")
    args = parser.parse_args()
    sim.STAGES.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=sim.STAGES, prefix="rally-") as temp:
        work = Path(temp)
        stage = sim.stage_tree(sim.data_tree(args.data), work / "stage")
        script = work / "scripts/classic_lua/main.lua"
        script.parent.mkdir(parents=True)
        script.write_text(SCRIPT)
        trace = work / "ships.csv"
        env = dict(os.environ, EE_AI_SCRIPTS=str(script.parent.parent), EE_AI_TEST_SPAWN="1", EE_PATH_TRACE=str(trace))
        flags = ["--seed", "833845691", "--map-type", "Large Islands", "--map-size", "Medium", "--difficulty", "Medium",
                 "--ai", "3", "--engine", "classic_lua", "--local-ai", "classic_lua", "--pt-rate", "44",
                 "--cheats", "none", "--lobby", "183=#4", "--lobby", "181=#4", "--quiet",
                 "--game-seconds", "360", "--wall-timeout", "300", "--report", str(work / "report.json")]
        subprocess.run(sim.command(args.exe.resolve(), stage, flags), env=env, check=True, timeout=350)
        check(trace)


if __name__ == "__main__":
    main()
