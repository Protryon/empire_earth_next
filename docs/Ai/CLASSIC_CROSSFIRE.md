# When two towers fire at one Classic army

An enemy sortie can interrupt a bombardment twice. A nearby
fighter can draw the lead weapon off a damaged tower. When a second
tower hits another escort, the original controller forgets the
first soldier's retreat. These decisions need separate tests. The first is about
what to shoot at. The second is about honoring a move the army has
already ordered.

The [full game checks](CLASSIC_ESCORT_RETREATS.md) support independent
withdrawals, now the default. The gun order remains under test. In
the staged battles they work well together. The extra caution against
a repairing tower has little support.

## What the orders do

* **Finish the tower** (`keepCrew`). During a regular attack, keep
  one siege engine on a damaged guard tower in a cluster. Require
  another armed tower of that player within twelve tiles when the
  rule first takes effect. The gun must outrange its target by
  more than half a tile, be within one tile of firing range and
  still have six free armed escorts within nine tiles. The other
  units can fight the sortie. Give up after fourteen seconds with
  no new low in the tower's health. Honor an active repositioning
  move by the wounded gun and release the assignment on a change
  of goal. A `fort.cover` marker identifies the gun and tower.
* **Keep both retreats** (`splitPosts`). When a tower hits an
  escort, order that soldier behind a nearby gun that can answer
  the tower. Keep a separate meeting point and eight-second timer
  for each tower. A second tower hitting another soldier no longer
  cancels the first order. This applies to raids and pushes as well
  as regular attacks. Track each soldier under just one tower and
  leave the rest of the group free. Use `fort.withdraw` and the
  accepted move to trace the orders.
* **Both** (`splitCrew`) combines those changes. A soldier already
  pulling back cannot count toward the six available guards.

## Isolating the two choices

The [staged results](results/classic_crossfire_fights.csv) contain
five comparisons against the same control. There are 136 distinct
fights per policy. Each control was rerun. Never add the control
rows from different comparisons together.

The first 48 settings give one, two or four Trebuchets the same 12
Longswords, 13 Pikemen and nine Longbows. They attack two or three
towers and a barracks. Eighteen defenders arrive all at once or
in three waves. In the other 88 settings, two or four guns and
20 or 32 escorts face three towers, a barracks and 24 reinforcements
across Bronze through Industrial. Both orientations are included.
Industrial uses Grenadiers for both infantry slots. Swapping the
labels gives the same soldiers. The scorer checks all eight such
repeats before counting each fight once.

| Orders | Towers destroyed | Barracks destroyed | Attackers lost | Killed by towers | Guns lost | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 198 | 68 | 2,424 | 1,068 | 255 | +29,900 |
| Finish the tower | 207 | 69 | 2,316 | 925 | 250 | +38,280 |
| Keep both retreats | 199 | 66 | 2,389 | 1,033 | 256 | +34,170 |
| Both | 204 | 67 | 2,324 | 918 | 253 | +37,050 |

All four versions in the table destroyed every tower and
barracks in the first 48 settings. Finishing the tower cut losses from 107 to
51 against waves and from 148 to 121 against the rush. With both
changes the counts were 48 and 124. The harder assault exposes a
tradeoff. With four guns, the original army lost 129 guns and
killed 17 barracks across 44 fights. With both changes it lost
134 and destroyed 15. The same contrast with two guns was 80 to
79 guns lost and three to four barracks destroyed.

Military exchange is the enemy's military losses at list price
less our own. It omits the destroyed buildings and lost production.
Use it alongside the objects destroyed, the casualties on each
side and the full-game economy.

Of 136 fights the gun order changed a command in 89. The army
lost fewer units in 35 fights, more in ten and the same number
in 91. Over the full set, the mean exchange improved by 61.6
per fight and the median change was zero. With both changes
the mean gain was 52.6 and the median was also zero. The
combined orders improved the exchange 66 times and worsened
it 40 times.

## Can the opponent repair fast enough?

A repair command came after the first changed shot in two costly
games. On 1988 the riders had already killed the gun when the
defender ordered the repair. On 2411 the gun was still firing.
The attacking AI has no access to the opponent's orders.

We added two alternatives to the gun order.

* `twoDrops` waits for a second record low in the tower's health,
  unless it is already at or below 75%. Seeing the same health
  twice counts once. That cost five tower kills and 14 extra
  attackers in the 136 fights compared with firing immediately.
* `regainTower` stops protecting the gun's target when the tower
  recovers above its recorded low. The other soldiers and the
  ordinary target picker can then change the gun's assignment.
  This produced the same totals as firing immediately in the
  absence of repairs.

In the [repair fights](results/classic_crossfire_repairs.csv),
the defenders have two Bronze towers, a barracks, a Composite
Bowman and one or three citizens. Three waves of four Cataphracts
and two Composite Bowmen arrive 18 seconds apart, starting at
30 or 48 seconds. The attackers have the same Trebuchets and
34 escorts as above. Play both orientations. In each of those
24 settings, also run the same citizens without repair orders.

An earlier schedule brought the last riders onto an occupied tile.
The harness rejected the displaced spawn. The table uses only the
complete schedule with the last riders due by 84 seconds.
All deployments require the expected tile, time and roster.
An accepted repair command needs a matching worker and tower.
The workers walk to the job and use the defender's starting
resources. They receive no free healing.

| Orders | Attacker deaths without repairs | With repairs | Killed by towers with repairs | Guns lost with repairs | Military exchange with repairs |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 104 | 125 | 91 | 25 | +32,650 |
| Finish the tower | 65 | 83 | 50 | 21 | +36,200 |
| Keep both retreats | 107 | 120 | 85 | 26 | +32,730 |
| Both | 68 | 86 | 53 | 21 | +36,050 |
| Wait for a second drop | 65 | 83 | 51 | 21 | +36,190 |
| Release on visible healing | 65 | 123 | 82 | 25 | +32,730 |

All 48 towers fell with every policy against active repair.
The control towers absorbed at least 24,083 HP of repairs. For
each tower, `restored_min` counts only hostile damage beyond its
starting health. A repair order does not prove that work finished.
All 48 workers also died. Their replacement cost appears in
`total_net`, separate from `military_net`. A worker death must have
a killing hit on that tick. With the combined orders, the exchange
improved in twelve of the 24 repair fights and got worse in five.
Mean change was +141.7 and median +5.

## Reproduce the fights

Use a temporary checkout with the tools from this report and
`data/ai` from `3559de1051`. Set `sim` to the absolute path of a
headless build with test spawning and `out` to a fresh absolute
directory. The recorded PGO executable's SHA-256 starts with
`c43b19697b56`. Use the same assets as the
[battle harness](CLASSIC_BATTLES.md). No manual AI switches are
needed for ordinary play.

```bash
set -euo pipefail
mkdir -p "$out"
b=tools/classic_ai/battles
p=tools/classic_ai/pilots/recovery/escort_trials
for arm in keepCrew splitPosts splitCrew twoDrops regainTower; do
    base=data/ai/classic_lua/siege.lua
    case "$arm" in
        splitCrew|twoDrops|regainTower) base="$out/keepCrew.lua" ;;
    esac
    patch -s -F0 -o "$out/$arm.lua" "$base" < "$p/$arm.patch"
    mkdir "$out/$arm"
    for panel in waves ages crossed repairs; do
        seconds=300
        case "$panel" in waves|repairs) seconds=315 ;; esac
        dest="$out/$arm/$panel"
        python3 -IB "$b/bombardment.py" "$panel" "$dest.json"
        python3 -IB "$b/run.py" "$dest" --exe "$sim" --replay "$dest.json" \
            --trial-siege "$out/$arm.lua" --seconds "$seconds" --jobs 1
    done
    for panel in combined repairs; do
        dest="$out/$arm"
        if [[ "$panel" == repairs ]]; then dest="$dest/repairs"; fi
        python3 -IB "$b/bombardment.py" "$panel" "$out/$arm-$panel.csv" \
            --rescore "$dest" --name "$arm"
    done
done
```

For each table concatenate the five corresponding CSV files in
loop order, keeping one header. A combined report verifies duplicate
deployments before keeping just one copy. Compare each trial to
its own adjacent control, with the same orientation and arrivals.
