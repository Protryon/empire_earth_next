"""Exercise the simulator's Lua weapon queries against every populated family and ammunition column."""
import argparse
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run
import scenarios as s


def inputs():
    units = s.objects()
    families = s.families()
    flare = s.read_table(s.exchange.TREE.with_name("dbunitset.csv"))["scenario_flare_unit_set"]
    excluded = {v for k, v in flare.items() if k.startswith("mUnitTypes[") and v != "-1"}
    source, target = {}, {}
    for name, unit in units.items():
        if unit["mIsEnabled"] == "0":
            continue
        source.setdefault(int(unit["mAmmoType"]), name)
        if name not in excluded:
            target.setdefault(unit["mFamily"], name)
    sources = [source[i] for i in sorted(source)]
    targets = [*target.values(), *sorted(excluded)]
    # Cover the named examples even if another class represents the same weapon.
    for u in (s.COPPER[0], s.BOW, s.PIKE, s.RAM, s.GUN, s.TOWER):
        if u not in sources:
            sources.append(u)
    for u in (s.TOWER, s.BARRACKS, "citizen", s.HORSE, s.GUN):
        if u not in targets:
            targets.append(u)
    cases = []
    for attacker in sources:
        ammo = int(units[attacker]["mAmmoType"])
        values = [0 if ammo < 0 or other in excluded else
                  int(families[units[other]["mFamily"]][f"mDamage[{ammo}]"]) for other in targets]
        cases.append((attacker, int(units[attacker]["row"]), values))
    return cases, [(name, int(units[name]["row"])) for name in targets]


SCRIPT = r"""
local M = {}
function M.configure(settings) return M end
function M.init() ai.reflex{militia=false,danger=false} end
function M.step(view, memory)
    local i = (memory.row or 0)+1
    local source = rows[i]
    if not source then return {} end
    for j, target in ipairs(targets) do
        local expected = source[3][j]
        local actual = ai.damage(source[1], target[1])
        local numeric = ai.damage(source[2], target[2])
        local ok = ai.can_hurt(source[1], target[1])
        local ids = ai.can_hurt(source[2], target[2])
        if math.type(actual) ~= "integer" or math.type(numeric) ~= "integer"
            or actual ~= expected or numeric ~= expected or ok ~= (expected ~= 0) or ok ~= ids then
            error(string.format("%s vs %s expected %d, got %s/%s, %s/%s", source[1], target[1],
                expected, tostring(actual), tostring(numeric), tostring(ok), tostring(ids)))
        end
    end
    memory.row = i
    if i == #rows then
        local function check_unknown(unknown)
            assert(ai.damage(unknown, "citizen") == 0 and not ai.can_hurt(unknown, "citizen"))
            assert(ai.damage("inf04_phalanx", unknown) == 0 and not ai.can_hurt("inf04_phalanx", unknown))
        end
        for _, unknown in ipairs({-1, 999999, "no_such_unit", false}) do check_unknown(unknown) end
        for _, unit in ipairs(disabled) do
            check_unknown(unit[1])
            check_unknown(unit[2])
        end
        assert(ai.damage() == 0 and not ai.can_hurt())
        print(string.format("factors.ok seat=%d pairs=%d", ai.me(), #rows * #targets))
    end
    return {}
end
function M.micro() return {} end
return M
"""


def check(lines, size):
    receipts = [line.partition("factors.ok ")[2].split(" |")[0].strip()
                for line in lines if " next next.print factors.ok " in line]
    if sorted(receipts) != [f"seat={seat} pairs={size}" for seat in (1, 2)]:
        raise ValueError(f"incomplete weapon survey {receipts}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new directory for the run and its trace")
    parser.add_argument("--exe", type=Path, default=run.sim.DEFAULT_EXE)
    parser.add_argument("--data", default="build/data-root")
    args = parser.parse_args()
    rows, targets = inputs()
    disabled = [(name, int(unit["row"])) for name, unit in s.objects().items() if unit["mIsEnabled"] == "0"]
    script = (f"local rows = {run.literal(rows)}\nlocal targets = {run.literal(targets)}\n"
              f"local disabled = {run.literal(disabled)}\n" + SCRIPT)
    args.seconds, args.jobs, args.policy = 195, 1, []
    with tempfile.TemporaryDirectory() as tmp:
        harness = Path(tmp)/"factors.lua"
        harness.write_text(script)
        case = s.Battle("factors", 2203, (s.PIKE,), (s.TOWER,))
        run.policy_games(args, [case], harness, Path(__file__).resolve())
    size = len(rows)*len(targets)
    check((args.out/"00000"/"trace").read_text().splitlines(), size)
    print(f"Both seats verified {len(rows)} attackers by {len(targets)} targets ({size} pairs each)")


if __name__ == "__main__":
    main()
