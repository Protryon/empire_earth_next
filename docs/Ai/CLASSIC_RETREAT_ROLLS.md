# Letting a worker finish a retreat

**Ordinary draws missed the benefit.** On three exposed
maps, remembering retreat destinations cost one citizen
on the ordinary draws and saved 490 over all twelve
games. The army did worse in some of the weakest games.
Take this to new maps before changing the default.

On [1228 P1 offset ten](CLASSIC_TEMPLE_ROLLS.md) a town
lost 60 citizens in two minutes. Fifty-seven were moving
after militia withdrawals. The [original playtest](CLASSIC_RETREAT_ORDERS.md#orders-back-to-the-original-destination)
also showed workers moving between two refuges during
an attack. Do repeated commands put them in danger?

## Identify the same people

Start in Prehistoric with the hospital changes. In Copper
or later, outside Deathmatch, consider a citizen still
moving with a goal after a withdrawal in the last twelve
seconds. The [three pilots](CLASSIC_ROLL_DEVELOPMENT.md#retest-repeat-retreats-on-the-copper-rolls)
omit that worker from a new militia order in different cases.

* [Exact](../../tools/classic_ai/pilots/recovery/samemove.patch)
  checks the worker's current individual destination against
  the new group request.
* [Nearby](../../tools/classic_ai/pilots/recovery/nearmove.patch)
  allows two tiles of separation.
* [Remember](../../tools/classic_ai/pilots/recovery/roll-remember.patch)
  checks the **last group destination** against the new
  one. Individual formation goals can differ. Record the
  tile only after a move accepted for the whole group.
  Clear it when the retreat expires or the worker rejoins
  a fight. This revisits `issuedmove` on today's scripts.

The [observer](../../tools/classic_ai/pilots/recovery/watchmove.patch)
logged the condition without skipping anyone and reproduced
all four controls' ticks and gameplay events after removing
the extra notices. For the first change, [verify both selections](../../tools/classic_ai/pilots/recovery/copper_retreats.py)
and the requested tile against the accepted commands. Track
the omitted workers in both games for two minutes. Also
count every worker selected for a retreat starting at the
first change through the common sample. Count repeated
selections of survivors as well as of people killed. The
same worker can appear many times.

## Recreate the heavy loss first

Retain the iron Temple rule only for [this diagnosis](results/classic_roll_recall_iron_games.csv).
Score all versions at minute 135.5 on 1228 P1 offset ten.
The [worst two-minute toll](results/classic_roll_recall_iron_losses.csv)
after the first ten minutes fell from 60 to 16 with Exact,
17 with Nearby and 30 with Remember. Overall deaths fell
from 264 to 206, 176 and 162 respectively.

In the [first affected groups](results/classic_roll_recall_iron_workers.csv)
deaths were identical. Both workers under Exact and all
three under Nearby survived the next two minutes. One
of thirteen under Remember died in both versions.
[Longer games](results/classic_roll_recall_iron_extensions.csv)
showed that Nearby and Remember delayed defeat until
minutes 162.16 and 152.50. All five games were lost.

## Remove the Temple change

Take the [same offset on 1228 plus 1238 P2 offset five
and 1240 P1 offset one](results/classic_roll_recall_home_games.csv).
The shared samples are at minutes 130, 150 and 150.
The [first groups](results/classic_roll_recall_home_workers.csv)
overlap across pilots and can start at quite different
times. Compare each only to its own original.

| Three pairs | Workers followed | Deaths within two minutes | Further selections of these workers | Repeated selections across the whole town |
| --- | ---: | ---: | ---: | ---: |
| Exact | 8 | 1 → 1 | 8 → 3 | 655 → 760 |
| Nearby | 19 | 1 → 1 | 28 → 18 | 1,321 → 780 |
| Remember | 40 | 3 → 2 | 110 → 42 | 1,358 → 14 |

None of those workers delivered resources in the two
minutes. The one extra survivor was on 1238. The earlier
orders avoided there affected more workers than the
individual goal comparisons. An altered group also
changes the formation for people still receiving an order.

| Total at common sample | Control | Exact | Nearby | Remember |
| --- | ---: | ---: | ---: | ---: |
| Citizens killed | 500 | 556 | 491 | 351 |
| Workers left | 171 | 146 | 151 | 203 |
| Army left | 52 | 24 | 20 | 13 |
| Army losses | 360 | 359 | 410 | 384 |
| Deposits | 152,254 | 143,446 | 177,709 | 182,649 |
| Lead after losses | −258,596 | −272,497 | −245,657 | −223,403 |

Remember saved 49 people on 1228, 125 on 1238 and cost
25 on 1240. In that last town repeated selections fell
from 119 to 11 but redirects rose from 64 to 257.
Across all three towns [deaths in the first two minutes](results/classic_roll_recall_home_losses.csv)
fell from four to two. The first ten minutes went from 22
to 17. Later changes account for almost all the difference
at the shared sample. On 1228 Exact and Nearby lost by
minute 150. The [extended control](results/classic_roll_recall_home_extensions.csv)
lost at 151.18. Remember and the control both hit the cap
on the initial clock. Use all offsets for Remember to test
whether the drop in repeated orders also helps elsewhere.

## Four rolls on all three maps

[Use the original controls](results/classic_roll_recall_repeat_games.csv)
and remember group targets. Extra draws are 0, 1, 5 and
10 at Copper. Keep 1240 and 1238 at minute 150. The
earliest finish on 1228 moves its shared sample to minute
125. These twelve pairs include the three that led us to
choose this rule.

| Total | Ordinary draws alone | All four rolls |
| --- | ---: | ---: |
| Citizen combat deaths | 342 → 343 | 1,680 → 1,190 |
| Bronze arrivals | 2 → 1 | 4 → 5 |
| Workers remaining | 167 → 245 | 661 → 887 |
| Army remaining | 42 → 22 | 152 → 187 |
| Army losses | 448 → 518 | 1,551 → 1,632 |
| Military exchange | +15,840 → +10,130 | +65,460 → +57,220 |
| Deposits | 192,120 → 192,156 | 705,318 → 783,955 |
| Opposing deposits | 380,869 → 376,528 | 1,555,088 → 1,534,770 |
| Lead after unit losses | −192,584 → −194,292 | −882,585 → −763,645 |

The [worker records](results/classic_roll_recall_repeat_workers.csv)
give a reason to pursue this beyond the aggregate score.
For all 90 citizens omitted from the first groups, the
last accepted order was a withdrawal to the same tile
less than twelve seconds earlier. Deaths over the next
two minutes fell from 13 to eight. Further pulls of these
workers fell from 124 to 50. Across all workers from each
first change to the cutoff, repeated selections fell from
4,875 to 21 and redirects from 5,226 to 3,012. Turnbacks fell from 1,252 to 541. An expired
retreat or a worker who has stopped can still receive a new
order to the same tile.

[Deaths across the entire town](results/classic_roll_recall_repeat_losses.csv)
fell from 18 to 15 in the first two minutes, 120 to 99 in
the first ten and 1,200 to 731 afterward. Among later
victims, 627 versus 367 had a militia retreat as the last
order before the recorded contact. Deaths while moving
after two withdrawals to the same tile fell from 287 to
zero. This does not tell us how many people died because
of repeated orders. The policy changes the rest of the
battle as well.

Each map had a better [average score](results/classic_roll_recall_repeat_spread.csv)
and at least one roll with a worse score. Seven pairs
improved and five deteriorated. Across just three maps
the mean gain was 9,912 and the gain in the weakest score
was 13,796. The average of each map's worst death toll
fell from 215 to 143, but the weakest army fell from
5.7 to 0.7. On 1228 offset five the town had only six
workers left against 38. On 1240 offset zero it lost
Bronze while on offset five it reached Bronze and saved
221 citizens. Keep these risks visible in the [fresh
test](CLASSIC_ROLL_DEVELOPMENT.md#repeat-group-destinations-on-unselected-maps).

## Did the town survive?

Both [one-sided timeouts](results/classic_roll_recall_repeat_extensions.csv)
on 1228 ended in defeat, at minutes 174.48 and 152.95.
Since another pilot had already shown the control losing
at 151.18 on offset ten, we also extended the [two
matching timeouts](results/classic_roll_recall_repeat_followup.csv)
on that offset. Remember lost at 152.50. All four pairs
on 1228 ended in defeat, the eight other pairs remained
unresolved through minute 150.

On offset ten, Remember changed play at minute 70.74,
before the original Temple decision at 83.05. The
iron-specific rule never triggered under Remember. The
two runs with and without that rule matched every tick
and gameplay event through defeat. These two results
come from the same changed game.

## Reproduction

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
through the campaign overlays. The following Bash recipe
includes 38 ordinary games and six longer replays. Reuse
completed runs that match. For a direct check of how
the policy handles separate formation goals, a partial
order, a changed destination, an expired retreat and a
return to combat, run `lua "$p/recall_tests.lua" "$scripts/rngremember00/militia.lua"`
from the repository root after creating the overlays.

```bash
campaign_arm attending militia all watchmove
campaign_arm precise militia all watchmove samemove
campaign_arm closeby militia all watchmove nearmove
campaign_arm remember militia all watchmove samemove roll-remember
campaign_arm ironqueue units all mintgate roll-ironqueue
for off in 00 01 05 10; do
    for change in attending precise closeby remember; do
        cp -R "$scripts/rng$change$off" "$scripts/rngiron$change$off"
        cp "$scripts/rngironqueue$off/units.lua" "$scripts/rngiron$change$off/"
    done
done
bank=$work/bank
seeds=(1228 1240 1238)
changes=(attending precise closeby remember)
for n in "${seeds[@]}"; do
    seat=$((1 + n % 4 / 2))
    for off in 00 01 05 10; do
        for arm in home remember; do run_game "$bank" "rng$arm$off" "$n" "$seat" 9000; done
    done
    case $n in
        1228) off=10 ;;
        1238) off=05 ;;
        1240) off=01 ;;
    esac
    for arm in attending precise closeby; do run_game "$bank" "rng$arm$off" "$n" "$seat" 9000; done
done
for arm in queue "${changes[@]}"; do run_game "$bank" "rngiron${arm}10" 1228 1 9000; done
python3 -I "$p/copper_retreats.py" "$bank" "$work/ironMoves" 1228,10 --iron
python3 -I "$p/copper_retreats.py" "$bank" "$work/homeMoves" 1228,10 1238,5 1240,1
python3 -I "$p/copper_retreats.py" "$bank" "$work/remAll" "${seeds[@]}" --arms remember
finish_moves() {
    local d=$work/$1 base=$2 b
    shift 2
    local pairs=()
    for b in "$@"; do pairs+=(--pair "$bank" "$d/games.csv" "$base" "$b"); done
    python3 -I "$p/copper_outcomes.py" "$work/bank_long" "${pairs[@]}" --plan > "$d/plan"
    python3 -I "$p/copper_casualties.py" "$d/losses.csv" "$d/games.csv" --orders --base "$base" --roots "$bank"
}
finish_moves ironMoves ironqueue ironprecise ironcloseby ironremember
finish_moves homeMoves home precise closeby remember
finish_moves remAll home remember
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$work/bank_long" "rng$arm$off" "$n" "$seat" 18000
done < <(sort -u "$work"/{ironMoves,homeMoves,remAll}/plan)
outcomes() {
    local d=$work/$1 base=$2 b
    shift 2
    local pairs=()
    for b in "$@"; do pairs+=(--pair "$bank" "$d/games.csv" "$base" "$b"); done
    python3 -I "$p/copper_outcomes.py" "$work/bank_long" "${pairs[@]}" > "$d/extensions.csv"
}
outcomes ironMoves ironqueue ironprecise ironcloseby ironremember
outcomes homeMoves home precise closeby remember
outcomes remAll home remember
python3 -I "$p/copper_stability.py" home remember "$work/remAll/games.csv" > "$work/remAll/spread.csv"
run_game "$work/bank_long" rngremember10 1228 1 18000
python3 -I - "$p" "$work" <<'PY'
from pathlib import Path
from types import SimpleNamespace
import sys
sys.path.insert(0, sys.argv[1])
import copper_panel as panel
work = Path(sys.argv[2])
for d in (work/"bank", work/"bank_long"):
    panel.audit.check_replay(SimpleNamespace(path=d/"rngremember10/1228"), d/"rngironremember10/1228")
both = [r for r in panel.stats.read([work/"remAll/games.csv"])
        if r["seed"] == "1228" and r["offset"] == "10"]
assert {r["policy"] for r in both} == {"home", "remember"} and len(both) == 2
panel.write(work/"remAll/tiebreak.csv",
            [panel.outcomes.extend(work/"bank", work/"bank_long", r) for r in both])
PY
cmp "$work/ironMoves/games.csv" docs/Ai/results/classic_roll_recall_iron_games.csv
cmp "$work/ironMoves/workers.csv" docs/Ai/results/classic_roll_recall_iron_workers.csv
cmp "$work/ironMoves/losses.csv" docs/Ai/results/classic_roll_recall_iron_losses.csv
cmp "$work/ironMoves/extensions.csv" docs/Ai/results/classic_roll_recall_iron_extensions.csv
cmp "$work/homeMoves/games.csv" docs/Ai/results/classic_roll_recall_home_games.csv
cmp "$work/homeMoves/workers.csv" docs/Ai/results/classic_roll_recall_home_workers.csv
cmp "$work/homeMoves/losses.csv" docs/Ai/results/classic_roll_recall_home_losses.csv
cmp "$work/homeMoves/extensions.csv" docs/Ai/results/classic_roll_recall_home_extensions.csv
cmp "$work/remAll/games.csv" docs/Ai/results/classic_roll_recall_repeat_games.csv
cmp "$work/remAll/workers.csv" docs/Ai/results/classic_roll_recall_repeat_workers.csv
cmp "$work/remAll/losses.csv" docs/Ai/results/classic_roll_recall_repeat_losses.csv
cmp "$work/remAll/extensions.csv" docs/Ai/results/classic_roll_recall_repeat_extensions.csv
cmp "$work/remAll/spread.csv" docs/Ai/results/classic_roll_recall_repeat_spread.csv
cmp "$work/remAll/tiebreak.csv" docs/Ai/results/classic_roll_recall_repeat_followup.csv
```
