# Who should turn back when a gun is hit?

**Keep the current rescue order for now.** Sending every nearby escort
cost 14 more guns in 72 attacks. Sending only troops already within
their weapon range plus two tiles saved 27 other soldiers across 408
attacks, but just one gun. The best result for gun survival came with
a four-gun battery.

## What Classic does

The [rally](CLASSIC_CAVALRY_CONTACTS.md) handles troops running ahead of
the guns. This test starts with a different question. A soldier has
already hit a gun. While the group has no active siege line, Classic
can issue an interception order to help that gun.

[The siege controller](../../data/ai/classic_lua/siege.lua) checks the
first threatened gun with an armed enemy soldier within nine tiles.
The call lasts up to eight seconds. The enemy must be outside known
defenses. Classic asks up to four uncommitted escorts within nine
tiles of the gun, closest to the attacker first. Each must be able
to damage that enemy. The rest keep their ordinary orders.

## Two guns against mounted defenders

Each row uses the same [72 starts](results/classic_rescue_light.csv).
Ten mounted units and four infantry escorted two siege weapons against
six riders or a mixed force of twelve. The setups cover both seats,
Bronze and Middle Ages, three starting distances and three levels of
fortification. All battles ran for up to seven simulated minutes.
Deaths include the guns. Net value counts the cost of enemy military
units and structures destroyed less the attacker's military losses.
The last column gives the change from Classic, summed over the starts.

| Order | Gun deaths | All deaths | Towers taken | Barracks taken | Net change |
|---|---:|---:|---:|---:|---:|
| Current | 45 | 280 | 69 | 61 | 0 |
| Visible tower range check alone | 45 | 280 | 69 | 61 | 0 |
| Skip rescue | 49 | 269 | 70 | 60 | +800 |
| Send everyone nearby | 59 | 340 | 64 | 59 | −9,565 |
| Highest damage multiplier first | 48 | 285 | 69 | 60 | −525 |
| In reach plus one, then multiplier | 48 | 272 | 70 | 60 | +540 |
| In reach plus one, then attack × multiplier | 49 | 286 | 68 | 60 | −1,250 |
| Up to four per distinct attacker | 45 | 280 | 69 | 61 | 0 |
| Up to two per distinct attacker | 48 | 271 | 69 | 61 | +790 |
| Attacker within four tiles of gun | 45 | 280 | 69 | 61 | 0 |
| Rescuer in reach plus two | 46 | 266 | 70 | 61 | +1,555 |
| Both distance checks | 46 | 266 | 70 | 61 | +1,555 |

Every median change in net value was zero. The ordinary group orders
alone killed all 648 defending soldiers over the 72 battles, as did
each rescue rule. Rewarding unit counters at this point changes which
escorts leave formation. It did little for the survival of the guns.

## Repeat the short rescue

The `stay` trial requires the enemy to be within the rescuer's
listed weapon range in whole tiles plus two. The first row reuses
the selection games. Only the other three rows are additional checks.

| Starting formation | Fights | Gun deaths | All deaths | Towers taken | Barracks taken | Mean net change | Median |
|---|---:|---:|---:|---:|---:|---:|---:|
| [Two guns](results/classic_rescue_light.csv) | 72 | 45 → 46 | 280 → 266 | 69 → 70 | 61 → 61 | +21.6 | 0 |
| [Four guns](results/classic_rescue_paired.csv) | 144 | 43 → 38 | 423 → 418 | 144 → 144 | 144 → 144 | +10.4 | 0 |
| [Trailing guns](results/classic_rescue_trailing.csv) | 72 | 38 → 39 | 223 → 219 | 60 → 63 | 63 → 64 | +13.8 | 0 |
| [Close formation](results/classic_rescue_close.csv) | 120 | 59 → 61 | 409 → 404 | 108 → 106 | 105 → 105 | −0.8 | 0 |
| All | 408 | 185 → 184 | 1,335 → 1,307 | 381 → 383 | 373 → 374 | +9.7 | 0 |

Of 408 pairs, 28 gained net value, 14 lost value and 366 tied.
There are 1,128 comparisons counting all the candidate rules and
reused controls. These are closely related deployments. Counting
them as 1,128 independent maps would greatly overstate the evidence.

The [comparison tool](../../tools/classic_ai/battles/battery_rescue.py)
regenerates each pilot from pinned sources. It checks the recorded
orders, simulation build, map, combat window, units and placement.
A group pilot alongside a siege pilot invalidates the comparison.

## Reproduce the battles

Use Bash, Python 3 and the [PGO simulator](CLASSIC_WEAPON_FACTORS.md).
Set `exe` to its absolute path and `bank` to a fresh absolute directory.
Run at the commit that adds this report. The battle scripts and arena
use the same game release as [the earlier trials](CLASSIC_CAVALRY_CONTACTS.md).
The group trial uses just the live defense check in the
[tower comparison](CLASSIC_TOWER_SIGHT.md).

```bash
set -euo pipefail
b=tools/classic_ai/battles
tables=docs/Ai/results
mkdir -p "$bank/live/build"
git archive e252cb0753 data/ai data/db data/lang | tar -xf - -C "$bank/live"
git archive HEAD tools | tar -xf - -C "$bank/live"
ln -s "$PWD/build/data-root" "$bank/live/build/"
git show 5a240f75b3:data/ai/lib/groups.lua > "$bank/published.lua"
python3 -IB - "$bank" <<'PY'
from pathlib import Path
import sys
bank = Path(sys.argv[1])
old = (bank/"live/data/ai/lib/groups.lua").read_text()
new = (bank/"published.lua").read_text()
start = old.index("-- [attack.c] the known defences near")
stop = old.index("local function defended(")
check = new[new.index("-- Building memory refreshes"):new.index("local function defended(")]
(bank/"sight.lua").write_text(old[:start]+check+old[stop:])
PY
d="$bank/arms"
generate=(python3 -IB "$b/battery_rescue.py" "$bank/live/data/ai/classic_lua/siege.lua" "$bank/sight.lua" "$d")
"${generate[@]}"
battle() {
    local out=$1 cases=$2
    shift 2
    (cd "$bank/live" && python3 -IB "$b/run.py" "$out" --exe "$exe" --jobs 2 --seconds 420 --replay "$cases" "$@")
}
for panel in light paired trailing close; do
    python3 -IB "$b/cavalry_contacts.py" "$panel" "$bank/$panel.json"
    battle "$bank/$panel" "$bank/$panel.json"
    pilots=("$d/stay.lua")
    if [[ "$panel" == light ]]; then pilots=("$d"/*.lua); fi
    for pilot in "${pilots[@]}"; do
        name=$(basename "$pilot" .lua)
        if [[ "$name" == sightNow ]]; then
            battle "$d/$name-$panel" "$d/groups.json" --trial-groups "$pilot"
        else
            battle "$d/$name-$panel" "$d/$panel.json" --trial-siege "$pilot"
        fi
    done
    "${generate[@]}" --score "$panel" --control "$bank/$panel" --output "$bank/$panel.csv"
    cmp "$bank/$panel.csv" "$tables/classic_rescue_$panel.csv"
done
```
