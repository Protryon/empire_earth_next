# The Canine Scout kept receiving army orders

Classic can claim the opening dog for exploration while the
home army still has it on its roster. Giving the dog one owner
stopped the conflicting attack orders. It also uncovered more
metal, mostly outside the immediate town. Whether that helps
the town survive is still an open question.

## How it happens

The five-second army pass can pick up a loose soldier between
30-second explorer updates. The opening scout code used
`ai.take` to claim an existing dog. That gives Classic control
of the unit, but leaves it in the army group's list. In all
eight known cases the [roster check](../../tools/classic_ai/pilots/recovery/roll-roster.patch)
found the dog in the home pool. It had no such membership in
two quiet cases. We matched each instrumented replay with the
original, including every tick and game event after removing
the observation.

The [handoff](../../tools/classic_ai/pilots/recovery/roll-draft.patch)
uses the existing `army.pool_take`, which also clears the
unit's old aim. It retains the explorer's original purchase,
timer, stance and destination selection. No changes to the
simulator or its random draws are needed.

The log names the first unit on an accepted order. We cannot
exclude a dog later in a group. A solo order is unambiguous.
No dog in these tests recorded a combat hit. Repeated orders
to explore often meant the previous one had been displaced.
We measured actual exploration as well.

## On 16 fresh maps

In the [registered test](CLASSIC_ROLL_DEVELOPMENT.md#measuring-what-the-dog-reveals)
on 1257–1272, the handoff changed commands in seven games.
The other nine replayed exactly. The [paired results](results/classic_roll_handoff_fresh.csv)
use the same player, map and opponent. No extra draws were
taken. The handoff precedes Copper, so its timing and the
subsequent draws can differ. Counts below sum the 16 starts.

| Observation | Original | Handoff |
| --- | ---: | ---: |
| Attack orders naming the scout first | 1,490 | 0 |
| Of those, solo attacks | 1,311 | 0 |
| Explore orders | 175 | 17 |
| Observations exploring / dog present | 402 / 710 | 505 / 531 |
| Dogs dead by minute 45 | 13 | 15 |
| Iron deposits known by minute 30 | 63 | 79 |
| Gold deposits known by minute 30 | 71 | 83 |
| Iron deposits known by minute 45 | 75 | 84 |
| Gold deposits known by minute 45 | 78 | 86 |
| Known iron / gold within 24 tiles by 45 | 39 / 42 | 40 / 44 |
| Iron / gold with at least one assignment by 45 | 41 / 51 | 44 / 55 |

The [map observer](../../tools/classic_ai/pilots/recovery/roll-map.patch)
sampled 1,384 times per side across the 16 games, roughly every
30 seconds for 45 game minutes. We checked the original ticks
and events throughout those openings. Any unit can uncover
a patch. These are distinct patches in the player's reports,
counted once per game. An assignment need not result in a
delivery. Six maps showed more known iron by minute 30 and
none showed less. Only one showed more local iron by 45.

Both versions reached Copper 16 times and Bronze 13 times.
Both finished with two wins, two losses and 12 games unresolved.
On 1262 P2 the handoff won at minute 98.7. Extending the
original at 150 reproduced the prefix and the original also
won, at minute 226.8.

For the economy and combat comparisons we stop together at
the last shared sample for each pair. Balance is deposits
minus worker and military losses at list price, relative
to the opponent. The [intervals](results/classic_roll_handoff_spread.csv)
resample 16 whole maps 10,000 times.

| Change per game | Mean | Descriptive 95% interval |
| --- | ---: | ---: |
| Deposits | +2,335 | −8,874 to +14,361 |
| Iron delivered | +245 | −1,113 to +1,565 |
| Gold delivered | +665 | −441 to +1,932 |
| Military exchange | −1,156 | −3,523 to +883 |
| Balance | +3,495 | −15,243 to +22,791 |
| Citizen combat deaths | +9.8 | −6.1 to +27.5 |
| Workers left | +11.1 | −4.8 to +27.3 |
| Soldiers left | +2.2 | −7.5 to +11.8 |

The higher citizen toll persisted when we dropped any one map.
The balance gain did not. On 1264, 1270 and 1271, Copper
slipped by 19.3, 5.2 and 14.5 minutes. There were 61, 85 and
82 additional citizen deaths. On 1257, 1262 and 1266 there
were 20, five and 52 fewer. The dog died earlier in every
changed pair, including some of the best results. We need
to check whether the new discoveries lead to useful mining
and avoid attributing each later battle to the dog.

## Why repeat the selected cases?

On the [ten development cases](results/classic_roll_handoff.csv)
we chose all eight known conflicts and two controls. We would
have drawn an optimistic conclusion using just those results.

* The handoff eliminated 4,333 recorded attacks including
  4,063 solo orders. Exploring rose from 166 to 348 samples
  of 865 per arm. Seven dogs died by minute 45 on the original
  and ten on the handoff.
* Iron patches known by minute 30 rose from 25 to 52. By
  minute 45 the count within 24 tiles fell from 25 to 24.
  Iron patches staffed at some point rose from 26 to 29.
* Seven towns reached Copper on the original and nine with
  the change. Both reached Bronze seven times. Citizen deaths
  fell by 404 and workers left rose by 379. After five
  extensions the record changed from zero wins and five losses
  to two wins and three losses. Five games remained unresolved
  per arm.
* On 1217 P2 the dog handoff changed a Stone loss to a win
  at minute 235.3. On 1135 P1 it changed a loss at minute
  214.2 to one at minute 121.4 without reaching Copper.

The next comparison of this exact handoff uses both seats on
1273–1288 and four offsets. A separate test can investigate
how to keep a dog nearer town. The new orders and the choice
of destination are different decisions.

## Reproduce the two comparisons

Start with the [historical recipe](CLASSIC_ROLL_RETESTS.md)
and [screen](CLASSIC_ROLL_SCREEN.md) in the same Bash session.
Keep the original controls in `$past` and `$screen`. These
commands use the original simulator and Classic scripts at
`ccd7dcb191` on both sides, with the same random civilizations
and Low Continental maps. The only extra draws here are zero.

```bash
campaign_arm roster explore all roll-roster
campaign_arm draft explore all roll-draft
campaign_arm sight explore all roll-map
campaign_arm trail explore all roll-draft roll-map
cases=(1219 1218 1221 1135 908 1217 1220 1223 1224 989)
for n in "${cases[@]}" {1257..1272}; do
    if ((n < 1257)); then
        field=dogs
        control=roster
        case $n in
            1219|1221|908|1217|1220) seat=2;;
            *) seat=1;;
        esac
    else
        field=kennel
        control=home
        seat=$((1 + n % 4 / 2))
    fi
    for arm in "$control" draft; do
        run_game "$work/$field" "rng${arm}00" "$n" "$seat" 9000
    done
    for arm in sight trail; do
        run_game "$work/${field}_eyes" "rng${arm}00" "$n" "$seat" 2700
    done
done
scouts() {
    python3 -I "$p/copper_scouts.py" "$@"
}
for field in dogs kennel; do
    args=("$work/$field")
    if [[ $field == dogs ]]; then
        args+=("${cases[@]}" --reference roster --controls "$past" "$screen")
        table=handoff
    else
        args+=({1257..1272})
        table=handoff_fresh
    fi
    args+=(--trial draft --eyes "$work/${field}_eyes")
    scouts "${args[@]}" --plan >"$work/$field.plan"
    while read -r n seat off arm; do
        run_game "$work/${field}_long" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
    done <"$work/$field.plan"
    scouts "${args[@]}" --longer "$work/${field}_long" >"$work/$table.csv"
done
python3 -I "$p/copper_seats.py" home draft "$work/handoff_fresh.csv" \
    --extra attacks solo_attacks hits moves explores dog_lost_45 exploring dog_samples \
    iron_seen_30 iron_seen_45 iron_within_24 iron_staffed_45 \
    gold_seen_30 gold_seen_45 gold_within_24 gold_staffed_45 >"$work/handoff_spread.csv"
for table in handoff handoff_fresh handoff_spread; do
    cmp "$work/$table.csv" "docs/Ai/results/classic_roll_$table.csv"
done
```
