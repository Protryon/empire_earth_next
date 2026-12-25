# Two riders when the next age has tied up the barracks budget

A town with fewer than four soldiers near a visible enemy siege
weapon already tries to train reinforcements. Sometimes every
available class fails the budget check even with idle stables,
ample food and enough metal in the bank. Waiting for the next age
can leave several minutes of uncontested fire.

Classic now makes one exception per epoch from Bronze onward. If no
ordinary replacement can start, a ranged siege weapon within 16
tiles of the town can justify a pair of melee riders. Keep 100
food after the pair and check the current stock of all five
resources. Use an idle producer within 22 tiles of the weapon on
connected land. Rank mounted choices by attack times speed. A
normally affordable soldier always wins over this exception. An
accepted order, even a partial one, consumes the exception and
starts the existing 90-second cooldown. A refused order can retry.
The log entry `siege.pair` gives the target, age, class, producer
and number accepted.

This is a decision about **when to pay for defenders**. The existing
militia still picks targets. The riders do not have to kill the
gun to protect people. They can also draw the attackers away from
workers. The order does not reserve specific units for a future
counterattack.

## What was available

Take the 128 control games from the
[fresh escort test](CLASSIC_ESCORT_COVER.md#reproduction).
In 53 games the measured player issued a siege response. In 25 it
issued one against a `gun_` class. In 15 it included a mounted
unit in such an order. These are nested samples. A response can
name an already engaged rider, so use a checkpoint to count the
actual force.

At the [first mounted response](results/classic_siege_relief_sight.csv)
there was a median of one armed mobile land guard within 14 tiles
of home and seven visible armed mobile enemies within 22. Fourteen
towns had exactly one mounted unit within 30 tiles, including
ranged cavalry. One had two. In nine there were no melee riders
near home free of an attack order. Training and timing limit how
often a flanking maneuver is even possible.

On seed 1887, seat 2, zero extra Copper draws, a single guard faced
20 visible enemies. Five idle military buildings could reach the
attack. All eight locally producible choices that fit the stock
were blocked. The player was holding 3,828 food, 1,914 gold and
1,914 iron for the next age. At the first opportunity to pay for
the pair, 62 seconds before the mounted response, it had enough food for the advance
but was short of both metals.

## The first emergency purchase

Replay all [25 artillery responses](results/classic_siege_relief.csv)
from Prehistoric, changing only the defending seat. In 19 the
command stream and play repeated. In six games on five maps a
stable accepted a pair. Each pair cost 240 at list prices. The
original pilot is `lastPair` in the tables. The integrated rule
reproduced all 25 pilot games, including 252,701 tick trace lines
and 1,698,101 game log lines. Neither repeat adds observations.

In the [matched windows](results/classic_siege_relief_windows.csv),
start both clocks at the first accepted purchase. Track the same
enemy weapon by ID. Count hits even after a shooter dies. Count
completed buildings separately from foundations. Exclude garrison
events with both coordinates at −10,000 from citizen deaths.
All six pairs have all three windows.

| Across six attacks | 60 s control / pair | 180 s control / pair | 300 s control / pair |
| --- | ---: | ---: | ---: |
| Citizens killed | 16 / 14 | 130 / 76 | 274 / 188 |
| Completed buildings lost | 29 / 30 | 54 / 45 | 78 / 65 |
| Guard towers lost | 4 / 4 | 11 / 10 | 15 / 13 |
| Damage from the named gun | 6,309 / 6,118 | 16,852 / 11,526 | 20,111 / 13,619 |
| All enemy damage taken | 28,460 / 29,212 | 77,403 / 77,433 | 125,475 / 118,643 |
| Military value lost | 300 / 660 | 1,555 / 2,605 | 2,755 / 4,510 |
| Enemy military value lost | 1,150 / 1,090 | 4,460 / 4,875 | 7,430 / 7,655 |

Three minutes gave both recruits time to train and engage. The
named gun dealt less damage in all six fights. The median decrease
was 616.5 hit points. Five towns lost fewer citizens, with a median
decrease of five across the six. The average decrease was nine.
Removing seed 1878 leaves 23 fewer deaths in the other five games.
The military exchange worsened by 635. Replacing 54 citizens alone
costs 2,700 food before counting production time, missed income
or buildings. This comparison values losses. It does not deduct
the cost of a dead soldier twice.

| Seed, seat, draw | Citizen deaths at 180 s | Gun damage at 180 s | Change in military exchange |
| --- | ---: | ---: | ---: |
| 1878, 1, 0 | 69 → 38 | 2,849 → 2,622 | −170 |
| 1887, 2, 0 | 10 → 2 | 3,537 → 1,751 | −430 |
| 1880, 1, 10 | 18 → 5 | 3,342 → 2,463 | −540 |
| 1881, 1, 10 | 15 → 16 | 1,713 → 1,488 | −240 |
| 1886, 2, 5 | 10 → 8 | 2,487 → 2,133 | +315 |
| 1887, 2, 5 | 8 → 7 | 2,924 → 1,069 | +430 |

The almost identical three-minute total damage matters. The
casualties changed more than the amount of incoming fire. In 1880
the targeted Trebuchet took zero damage on either branch in this
window. Persian Cavalry killed 12 citizens in the control and none
in the trial. A Cataphract died to that cavalry. Five workers
died to Ballistae on both branches. In 1887 at zero draws the
control ultimately killed the gun inside three minutes. The trial
interrupted its fire sooner and left it alive. Counting gun kills
alone misses both results.

## Check the rest of the game

At common clocks across all 25 pairs, combat killed 3,611 land
workers before and 3,534 after. The military exchange improved by
355 and the delivery lead improved by 8,957. The latter remained
deeply negative at −1,351,051. The defending seat had 13 more
soldiers and 12 fewer workers. Two earlier defeats ran past 150
minutes with the change. [Extend them](results/classic_siege_relief_finishes.csv)
to a 300-minute limit. Both still lost. Across the three affected
defeats, the towns lasted about 7m38s, 8m15s and 8m55s longer.
Both arms ended with 11 defeats and 14 mutual time limits.
This selected sample tests emergency defense in losing positions.
It cannot estimate an overall change in win rate.

Two later hiring decisions explain the lower worker count.

* On 1887 at zero draws the town still had 118 land workers for
  85 jobs about 277 seconds after the purchase. By the last sample
  its job target was 45 with 73 workers. The control had 80
  workers. The two sides paid for the next age on the same tick.
* On 1880 at ten draws the trial had 157 workers versus 136 after
  about 472 seconds. By 652 seconds the counts were 166 and 163.
  The trial then lost 13 workers and queued one replacement over
  the last two minutes. The control lost two and queued 14.
  Both had lost 32 citizens on the map since the purchase. The
  control had ordered 76 replacements and the trial 55. Some
  orders had yet to produce a worker. Check `labor.jobs`, current
  danger, and the availability of a garrison during the later raid.

## Check against the current army and escort orders

The historical controls predate the corrected troop count and the
change in how infantry take cover. Use both newer behaviors on
both sides at `51513c052a`. Compare the stock defender against the
integrated rule here, called `saveTown`.

First, [revisit the six starts](results/classic_siege_relief_repeat.csv)
where the old pilot had paid. Four still bought riders. Two never
had the same opportunity. Over the first [matched three minutes](results/classic_siege_relief_repeat_windows.csv)
citizen deaths fell from 57 to 42, a median change of −4.5 among
the four purchases. Include only 150.310 seconds for 1881, which
ran into the game limit. Damage by the named gun rose from 13,788
to 14,536. The military exchange worsened by 700. Completed building
losses rose from 28 to 38. Three of the four changes were −2, −1
and zero buildings. The other was +13.

That fourth case was 1887, seat 2 with five extra draws. The same
tower fell after 38 seconds on both branches. At 46 seconds the
first Cataphract went after the Trebuchet. The attacker turned a
group of 38 on it. The rider hit the engine four times for 120
damage before dying. The second attacked 40 seconds later and hit
once for 30. The stable and barracks both fell within 131 seconds.
The attackers then destroyed the granary, farms and a capitol.
This was a real loss of buildings, even though 66 fewer citizens
died by the final common clock.

Across the six starts the military exchange improved by 1,365
(mean +227.5, median −60 per pair). Delivery lead improved by
5,924 (mean +987.3, median −82). That one map explains both
improvements. The defenders had 53 more workers in total at the
common clocks. Two still lost on each side, the other four timed
out. Losing on 1887 at zero extra draws took 280 seconds **less**
with the riders. The benefit in selected battles is clearer than
the effect on survival.

Then run 16 new maps (1889–1904), both seats, from Prehistoric,
random civilizations and no extra Copper draws. The two control
logs on each map match after removing the marker. There are 16
independent map starts and [32 seat comparisons](results/classic_siege_relief_fresh.csv).
In 30 of those the new order never fired. In the two that changed,
the AI bought the pair on different maps.

| First order to five minutes | 1897 seat 1 | 1900 seat 2 |
| --- | ---: | ---: |
| On-map citizen deaths | 23 → 14 | 9 → 3 |
| Completed buildings lost | 8 → 4 | 15 → 15 |
| Guard towers lost | 2 → 0 | 0 → 0 |
| Damage by the named gun | 7,536 → 4,507 | 3,115 → 2,207 |
| Military exchange | +795 → +1,290 | +1,200 → +840 |

The [shorter windows](results/classic_siege_relief_fresh_windows.csv)
tell a different story about people. At three minutes both tests
had more citizen deaths, 4 → 14 in total. At five minutes it was
32 → 17. At both horizons the named gun did less damage on both
maps. On 1900 it died 5.6 seconds earlier. On 1897 it survived
both windows.

At the common game clocks the defenders had 36 more workers and
two fewer troops. They lost 124 fewer citizens in combat, with
129 fewer on 1897 and five more on 1900. Delivery lead rose by
20,281, including 19,983 on 1897. Military exchange fell by 995.
[Means per seat](results/classic_siege_relief_fresh_effects.csv)
were +634 delivery lead and −31 exchange, with medians of zero.
Four wins, four losses and 24 time limits on both policies. No
pair needed a longer comparison. The rule ships for its limited
cost, reduced artillery damage and repeated five-minute protection.
This bank gives little evidence about the wider game. Keep the
cost of the riders and the occasional earlier loss of a town visible.

## What the replays can distinguish

The [two saved decisions](results/classic_siege_relief_draws.csv)
on 1887 and 1880 let both policies consume 0, 1, 5 or 10 extra
local AI random draws just before the purchase. Compare matching
prefixes of the draw sequence. Both zero-draw branches reproduced
the corresponding uninterrupted starts. At 180 seconds every
offset gave the same citizen losses and the same named gun damage
within each policy. The 1880 purchase with one draw changed world
checks after 116.394 seconds and unit checks after 145.464 seconds.
The military exchange did change. Most branches were identical
over this short window. These are two battles.

A [parallel recruitment trial](results/classic_siege_relief_parallel.csv)
spent at most 240 at multiple idle producers instead of waiting
for both riders at the same stable. On 1887 a Cataphract and two
Phalanxes cost 240. Four citizens died in the first three minutes
versus two with the riders, and the age payment was 38.988 seconds
later. On 1880 one Cataphract and one Pilum cost 190. Eleven died
versus five. Both parallel orders spared one more building at
three minutes. Keep the pair for the civilian benefit. The first
comparison holds both budgets equal, the second does not.

## Reproduce the comparisons

Use the [fresh banks and PGO build](CLASSIC_ESCORT_COVER.md#reproduction),
including the 9f9899cd14 checkout and the same two incumbent files.
Leave the other seat alone. Add the patch
[`lastPair`](../../tools/classic_ai/pilots/recovery/escort_trials/lastPair.patch)
to a copy of `classic_lua/militia.lua` for the trial seat next to
the same `main.lua` Copper marker. To check the integrated rule, use
the released militia file instead, with the same marker.
Freeze the overlay throughout each experiment. Set `root` to the
directory of game banks and `out` to a new analysis directory.

```bash
p=tools/classic_ai/pilots/recovery
mkdir -p "$out"
python3 -IB - "$out/positions.csv" <<'PY'
import csv, sys
with open('docs/Ai/results/classic_siege_relief.csv', newline='') as f, open(sys.argv[1],'w') as g:
    w = csv.writer(g)
    w.writerow(('seed','seat','offset'))
    for r in csv.DictReader(f):
        if r['policy'] == 'home':
            w.writerow((r['seed'],r['seat'],r['offset']))
PY
python3 -IB "$p"/copper_counterfire.py "$root"/rng_field{1,2} \
    "$out"/positions.csv "$out"/pairs.csv --baseline home --trial lastPair \
    --modules militia.lua --longer "$root"/rng_field_long{1,2}
python3 -IB "$p"/copper_siege_relief.py "$root"/rng_field{1,2} \
    "$out"/pairs.csv "$out"/windows.csv
```

The game scorer checks both openings, scripts, clocks, tick traces
and the absence of a change in unused cases. The window scorer
requires a successful train command at the same producer for the
reported unit class on the first changed decision. `observed_ms`
records any early cutoff.

For each of the 15 observations, repeat `home` in `rng_ride1` or
`rng_ride2` with `--verify-save-at-ms request_ms` from the sight
table. This is 75 seconds before the first mounted response, rounded
down to a game second. Use the original harness and binary with
`breach_resume.py`. Save the three continuations under
`$out/observations/REQUEST_MS/{control,rideSight,ridePay}`. The
control has no change. The other two take the matching
`--militia-patch` from [escort_trials](../../tools/classic_ai/pilots/recovery/escort_trials/).
Stop 120 seconds after the ceiling of the first response in seconds
or play to the original finish if earlier. Strip only the observer
messages when comparing logs. The observer reports options to pay
for **one** unit, including an unknown budget status before Bronze.
An option needs at least one idle reachable producer close enough
to help. Multiple options can refer to the same building.

```bash
python3 -IB "$p"/copper_siege_scout.py "$root"/rng_ride{1,2} \
    "$out"/observations "$out"/sight.csv
```

For the two saved decisions use the unmodified `home` checkpoints
above. For the mixed production check apply `quickBuy.patch`
instead of `lastPair.patch`. For each extra draw count, apply
`lastPair.patch` and then the generated patch in that order.
The first player uses a private Lua namespace. On replay, patch
context and new imports are rewritten for that player just as
they are at game start. All 13 affected replays reproduced their
simulation ticks after that correction. Three sets of diagnostic
offers changed. The table uses the corrected observations.

Set `pilot` to the lastPair overlay directory, `exe` to the same
binary, and `harness` to `tools/classic_ai` in the original checkout.

```bash
export EE_AI_EXP=deposits,spending
python3 -IB "$p"/copper_siege_roll.py patches "$pilot/militia.lua" "$out/draws"
args=()
for test in "1887 2 00 7630000 8006" "1880 1 10 8100000 8476"; do
    read -r seed seat offset ms stop <<<"$test"
    base="$root/rng_ride$seat/rnghome$offset/$seed"
    full="$root/rng_field$seat/rnglastPair$offset/$seed"
    dest="$out/rolls/$ms"
    mkdir -p "$dest"
    for name in {save,spend}{0,1,5,10}; do
        python3 -IB "$p"/breach_resume.py "$base" "$ms" "$dest/$name" \
            --seat "$seat" --exe "$exe" --harness "$harness" --stop-seconds "$stop" \
            --militia-patch "$p"/escort_trials/lastPair.patch \
            --militia-patch "$out/draws/$name.patch"
    done
    args+=(--case "$base" "$full" "$ms" "$dest")
    for name in lastPair quickBuy; do
        python3 -IB "$p"/breach_resume.py "$base" "$ms" "$dest/$name" \
            --seat "$seat" --exe "$exe" --harness "$harness" \
            --militia-patch "$p/escort_trials/$name.patch"
    done
done
python3 -IB "$p"/copper_siege_roll.py score "$out/rolls.csv" "${args[@]}"
python3 -IB "$p"/copper_siege_roll.py races "$out/races.csv" "${args[@]}"
```

For the two checks on `51513c052a`, use the same PGO executable,
stock Classic scripts from that revision on both seats and the
Copper marker on the measured seat. The `home` overlay contains
only `main.lua`. Copy it to `saveTown` and add the integrated
`militia.lua`. Use the verified seat banks `rng_fort1` and
`rng_fort2`.

```bash
for test in repeat fresh; do
    python3 -IB - "$test" "$out" <<'PY'
import csv, sys
test, root = sys.argv[1:]
with open(f'docs/Ai/results/classic_siege_relief_{test}.csv') as table, open(f'{root}/{test}-in.csv', 'w') as out:
    writer = csv.writer(out)
    writer.writerow(('seed', 'seat', 'offset'))
    for r in csv.DictReader(table):
        if r['policy'] == 'home':
            writer.writerow((r['seed'], r['seat'], r['offset']))
PY
    python3 -IB "$p"/copper_counterfire.py "$root"/rng_fort{1,2} \
        "$out/$test-in.csv" "$out/$test.csv" --baseline home --trial saveTown \
        --modules militia.lua --effects "$out/$test-effects.csv"
    python3 -IB "$p"/copper_siege_relief.py "$root"/rng_fort{1,2} \
        "$out/$test.csv" "$out/$test-windows.csv"
done
```
