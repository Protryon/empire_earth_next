# Searching for the last opponent

For the follow-up covering a [single visible, armed
target](CLASSIC_LAST_ATTACK.md), see seed 823. The search
in pairs described here still requires an empty contact list.

## An empty town on 763

At 187:30 on seed 763, the first player had only [one
Prophet](CLASSIC_TEMPLE_CREWS.md#last-unit-on-763). The second
player had already explored the land. It kept sending 48
troops to the old town and taking them home when there
was nothing left to attack. This match was still going
after 210 minutes.

We replayed from 178 minutes. An [observer](../../tools/classic_ai/pilots/recovery/emptywatch.patch)
logged what the second player could see and remember at
each arrival. All 2,247 checksums matched the control. At
184:11 there were still two walls in memory. At 189:58
there were no visible or remembered targets. The observer
sampled 77 reachable land points, all explored, 25 now
under fog. The entire party survived the journey and there
was no threat at home.

## What the army does

When an intact town attack reaches an empty destination
from Bronze onward, it can look for the last enemy. The
[rule in the army script](../../data/ai/classic_lua/army.lua)
requires at least 20 members, no threat at home, a single
remaining enemy and no visible or remembered units of
that enemy. The script skips this work if it has already
used more than 70% of its instruction budget.

It samples a grid at least eight tiles apart, up to 20 rows
and 20 columns. It keeps explored points outside current
vision that land units can reach from home. Each pair
receives a normal move order. If the site list is too long
the next search starts farther down the list. An unpaired
member stays with the group. The army uses the same group
for accounting and stops searching after 150 seconds, a
casualty, a threat at home, sight of a building or sight
of three armed opponents. It can then form another party.

This is a limited search. A point has to be in explored
territory. An island, a haven between grid points, a hidden
building still in memory or a map with several opponents
can still stall a game.

## What changed

* In [the saved position](results/classic_pressure_lasttown.csv)
  `sweeppairs` split the party, `turnsearch` added rotation
  and the single-opponent check, and `searchline` added
  [rosters](CLASSIC_ATTACK_ROSTERS.md). All three finished
  at 11,469,371 ms. Match each policy to the control with
  the same `last_sample_ms`. The [orders](results/classic_pressure_lasttown_push.csv)
  cover each comparison through that sample.
* [From Prehistoric](results/classic_pressure_searchfinal.csv),
  `safesweep` added the regrouping checks for buildings and
  multiple armed units. It sent 24 pairs at 11,397,779 ms,
  landed the first hit of this search at 11,466,749 ms and
  killed the Prophet with a Bronze Cannon at 11,469,314 ms.
  The win took **71.6 seconds** from dispatch. All 13,432
  checksums matched the full `searchline` run. At the last
  shared sample against the original rule both sides of the
  comparison had 219 workers, 85 troops, 293 military losses
  and 220,484 in deposits. The game log covers the last few
  seconds after that sample.
  [Attacks](results/classic_pressure_searchfinal_push.csv) and
  [raids](results/classic_pressure_searchfinal_raid_parties.csv).
* The [other two arrivals](results/classic_pressure_safecheck.csv)
  on [16 fresh maps](CLASSIC_TOWN_DEFENSE.md) stayed unchanged.
  On 803, 27 of 28 troops made it. On 805 all 48 arrived and
  the ordinary rule was already about to win.
  All 1,763 and 5,705 checksum records respectively matched
  the original replays. [Orders](results/classic_pressure_safecheck_push.csv).

One rescued win shows that the army can finish a particular
kind of stalled game. We have no estimate of how often that
will matter in play.

## Reproduction

Use the [Bash duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction),
[window and score helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
and `results` from [raid testing](CLASSIC_RAID_TARGETS.md#reproduction).
Keep `run299` as in [the fresh games](CLASSIC_TOWN_DEFENSE.md#reproduction).
Start with those 793–808 controls, `set_base f8700e0ed2` and
`exe` pointing to `d4dd23706e`. Use the current pilot recipes.

```bash
search_scores() {
    results "$1"
    python3 -I "$p/push_orders.py" "${games[@]}" >"$work/${1}_push.csv"
}
games=()
play_window safecheck 803 2 45 70 safesweep
play_window safecheck 805 2 45 132 safesweep
search_scores safecheck
for n in 803 805; do
    ticks=$work/safecheck/safesweep/$n/ticks
    cmp -n "$(wc -c <"$ticks")" "$ticks" "$work/saves/selfplan/$n/resume-2700000/ticks"
done
```

Change `exe` to `e362e762cc` and use a fresh `saves/selfplan/763`
directory. The 45-minute save from the earlier attack study
cannot supply this later window.

```bash
set_base 854ad8df6b
games=()
play_window search 763 2 178 210 emptywatch sweeppairs turnsearch searchline
search_scores lasttown
cmp "$work/search/sweeppairs/763/ticks" "$work/search/turnsearch/763/ticks"
cmp "$work/search/turnsearch/763/ticks" "$work/search/searchline/763/ticks"
```

For the full runs change `exe` to `caa65b9f5c`. Both players
use the group membership fix. Only P2 gets the search rule.

```bash
set_base 9c7ba6631f
mkdir -p "$base/lib"
git show 9c7ba6631f:data/ai/lib/groups.lua >"$base/lib/groups.lua"
seeds=(763)
for tag in selfplan searchline safesweep; do
    play_pressure "$work/fullsweep" "$tag" 763 2 12600
done
cmp "$work/fullsweep/searchline/763/ticks" "$work/fullsweep/safesweep/763/ticks"
score_pair "$work/fullsweep" selfplan safesweep searchfinal --module army.lua
for tool in push_orders raid_parties; do
    python3 -I "$p/$tool.py" --scores "$work/searchfinal.csv" \
        "$work/fullsweep/selfplan" "$work/fullsweep/safesweep" >"$work/searchfinal_${tool%_orders}.csv"
done
grep -E 'sweep\.|victim=16778255 ' "$work/fullsweep/safesweep/763/game.log"
lua "$p/town_search_tests.lua" "$work/scripts/safesweep/classic_lua/army.lua"
```
