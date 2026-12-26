# Classic under sustained pressure in game five

The human played a custom civilization with Expansionism and spear
bonuses against Kingdom of Israel on Continental. There was one
computer opponent. The human deliberately paused after destroying the
first defense. This is a useful recovery test. Do not project a win
rate from it. Keep the playtest log and private chat off the branch.

The [player-seat replay](CLASSIC_BRONZE_MATERIALS.md) tests
the same opening with Classic in both seats. Those simulations
have different orders and opponents from the recorded playtest.
The [Stone defense trials](CLASSIC_STONE_DEFENDERS.md) repeat
the decision to replace missing spearmen and follow individual
recruits through their first fight.
The [Bronze reserve tests](CLASSIC_MINE_RESERVES.md) keep
the last miner working while the army rebuilds. They also track
workers trained while raiders are in town.
The [hiring tests](CLASSIC_HIRING_CENTERS.md) follow those
replacements out of the town center and count which workers
manage to deliver a load.
The [barracks replays](CLASSIC_BARRACKS_RECOVERY.md) follow the
other seat after it lost its only barracks. Infantry requests could
wait more than 20 minutes for a new training site and a purchase.

## When did income fall behind?

By 65 minutes the human had received 25,619 resources and the AI
22,553. The AI still had 97 land workers against 93 and 14 boats
against 13. It reached Bronze at 73m22s, 59 seconds before the human.
The first large metal deficit predates the collapse of the defense.

| First 65 minutes | Food | Wood | Stone | Gold | Iron |
| --- | ---: | ---: | ---: | ---: | ---: |
| Human | 9,957 | 4,680 | 1,653 | 3,116 | 6,213 |
| Classic | 12,097 | 4,395 | 645 | 1,935 | 3,481 |

* In minutes 20–30 the human averaged 14.6 gatherers on metal to
  Classic's 2.4. In minutes 30–45 it was 29.8 to 19.1. The economic
  response to the first raids deserves a separate test.
* In minutes 60–65 Classic earned 724 per minute against 691.
  It assigned 39 gatherers to metal against 34 and received 225
  per minute in gold and iron against 255. More assignments alone
  did not close the gap.
* In minutes 75–90 Classic earned 792 per minute against 1,005.
  In minutes 105–120 that fell to 305 against 1,058. No gold
  arrived for Classic during those fifteen minutes.
* At 135 minutes its 11 remaining citizen units were all boats.
  It also had two army units and 21 completed buildings. The
  recording stops without a final result.

[Income samples](results/classic_fifth_income.csv) include all
positive stock credits, including refunds. The playtest does not
separately trace every deposit. A worker with a gather order can be
travelling. The worker column subtracts boats. Losses from the
period counters include boats and noncombat causes. Use the combat
log separately for land citizen deaths.

## Human orders and movement

* **Shift queue.** A builder kept pending worksites in a separate list.
  A later gather order could start before those sites and keep the
  worker busy indefinitely. The simulation now transfers pending
  construction and repair jobs into the main queue in click order before
  appending another job. The [command test](../../crates/ee_sim/tests/standalone_ai.rs)
  issues move, repair, move, repair and gather. A subsequent unqueued
  move must still cancel both lists.
* **Formations.** Reissuing an order over the current ranks could make
  stationary members of the same group look like obstacles. The
  [destination check](../../crates/ee_sim/src/units/groups/ag_destinations.rs)
  now ignores the other members of that order for human land formations,
  including Long Line. Unrelated stationary units still count.
* **Auto-fishing.** A boat that gave up on a route after repeated
  collisions could lose its fishing job. The [collision tests](../../crates/ee_sim/src/units/movement/pm_tests/collisions.rs)
  cover both ways the path can fail. Empty boats look for fish,
  loaded boats look for storage, and boats exploring for fish resume
  their search. A later Shift order takes priority over retrying.
  This addresses one cause of idle boats. The playtest log did not
  record a reason for each stop.

## Why the ostrich herd grew

Grazing adults could cross the terrain region recorded when their
herd formed. The game then rejected a newborn on its parent's tile
even when the herd had room. A rejected chick could start another
breeding herd. In one saved tick, the herd had two of four slots
occupied and the tile reported region 3 while the herd stored 2.

The [admission test](../../crates/ee_sim/src/cp/herd_world_tests.rs)
checks that a parent still in the herd can bring its own held young
across this boundary. The child and parent must reference each other.
The species, owner and herd capacity checks still apply.

We ran the wildlife simulation twice from the same generated opening
on seed 336257649. Both runs continued past the standalone session's
end flag for the same 80,896 ticks, with normal birth timers. All
411 samples matched the counts of individual live birds to their
herds. Neither run included the human's hunting or other orders.

| Game time | Original birds | Original herds | Fixed birds | Fixed herds |
| --- | ---: | ---: | ---: | ---: |
| 0m02s | 4 | 2 | 4 | 2 |
| 11m42s | 10 | 3 | 7 | 2 |
| 41m42s | 26 | 6 | 7 | 2 |
| 84m18s | 51 | 11 | 7 | 2 |

The original two herds had room for three and four birds. Other
maps can have different capacities.

## Why the game continued

At 133m30s the population of 13 consisted of 11 fishing boats and
two Bronze Frigates. Both frigates were hitting targets as the
question came up. One scored another hit at 135m16s. The last
unit records identify both ships by matching the source of the
hit to the unit ID in the loss report. The
[survival check](../../crates/ee_sim/src/units/players/game_over.rs)
counts vital military ships and excludes naval citizens. Either
frigate was enough. No missing land citizen is needed to explain
the delay.

## What happened to the distant food patch

The last site sample before 34m51s and the first sample afterwards
showed three berry sites with six workers apiece and a fourth with
none. Both distant sites were 29 tiles from town. Each had a drop
site and no tower. The empty one had a danger score in the later
sample. It was also empty in earlier samples with no danger score.
The samples report assignments, so they cannot tell us what a
specific worker was doing between them.

Four accepted construction orders led to four completed settlements
lost to the opponent on tile (67, 65). The game log gives the
location at loss. Match the building ID to the earlier build order
to get the timing.

| Start | Loss | Time from order to destruction |
| --- | --- | --- |
| 2m46s | 24m26s | 21m40s |
| 26m24s | 35m18s | 8m55s |
| 38m56s | 74m41s | 35m45s |
| 78m42s | 87m16s | 8m34s |

The empty site's drop disappeared in the next sample after the
second loss. A site report has no drop ID. It cannot prove this
settlement served only that patch or was idle its whole life.
The [berry settlement trials](CLASSIC_BERRY_SETTLEMENTS.md)
followed the actual deposits in paired Classic games. Waiting for
workers before the first remote settlement disrupted expansion.
Classic now checks whether an empty patch already has usable
storage before paying for a second settlement.

The [farm capacity tests](CLASSIC_FARM_CAPACITY.md) found another
cause of delayed food production. Four unfinished fields could
hold up a new granary even when builders considered them unsafe.
On this opening the revised rule advanced the payment by 92 seconds
but barely changed the first delivery. The military exchange was
worse in all four repeats. On the broader sample eight of nine
affected maps gained deliveries on average.

## Follow the worker orders

The [order audit](results/classic_fifth_orders.csv) found 169 accepted
militia retreat commands covering 1,221 worker selections and 283
distinct workers. The 81 home alarms were a subset of the decisions.
There were 635 repeat selections within twelve seconds of a previous
withdrawal. Of the 157 additional recalls around danger zones, 68
came within three seconds of a gather order. The log separately shows
54 selections for a route near a hostile guard tower.

Of 329 land citizens killed in combat, 253 were moving with a militia
retreat as their last order. Seven more were moving after an area
recall and 18 after a tower recall. The log establishes what they were
doing when killed. Only a controlled trial can measure the cost of
letting them stay.

The new default keeps people on their jobs during a losing fight.
Soldiers still screen a threatened site. The home alarm still delays
the next outgoing raid. Recent attacks still discourage new jobs at
the site. A boat's escape no longer calls land workers home. A route
through a hostile tower and an abandoned hunting ground still get
specific route corrections. A small, winnable local militia defense
can still involve workers.

## Why some woodcutters were recorded at a building

Of 82 tree loss reports, 59 workers were moving at first contact, 15
were gathering wood, five were building, two were idle and one was
fighting. In all five builder cases, Classic had given that worker an
accepted repair order before the first recorded hit. The last three
reports all kept the warning on tree 229 active.

The last three repair orders were for the same unfinished university
at (55,60). Classic recorded a tower at (72,52) 5.7 seconds before
the first order. The tower killed the first two workers in one hit
each. A pikeman killed the third. All three died more than 20 tiles
from the foundation. The university was lost at 1 HP. The
[repair walk](CLASSIC_REPAIR_WALKS.md) needs a separate check.

The [crew reassignment check](CLASSIC_TREE_JOBS.md) now ends a trip
on a confirmed building job unless an attack is already in progress.
Travel remains relevant. A worker killed on the way to the forest can
warn the next crew.

## Counterattack work list

The game recorded 27 `siege.respond` decisions on seven guns. All 27
correspond to accepted single-unit attack orders, involving 17 distinct
units. In 25 decisions the selection was also one unit. Twice a second
unit was already attacking that gun. The log shows a direct response
and no staged cavalry flank (`siege.form`). A single new order can join
an ongoing fight. It tells us little about how many soldiers reach
the gun at the same time.

Classic now reports the accepted count as `sent`, the full selection as
`selected`, the number already on target as `continuing` and the available
pool as `eligible`. The `cavalry` count still covers the entire selection.
Older logs used `sent` for the selection. Match each decision to the
preceding accepted attack at the same time for that player and target.

Four full games chosen for frequent responses (1954 seat 2, 1951 seat 2,
1961 seat 1 and 1952 seat 2) gave 286 selections across 164 responses.
The engine accepted 208 new orders, with 120 single-unit commands.
These totals include melee siege. Replaying the same four openings with
the extra fields reproduced every tick and every other byte of the logs.

1. [Tested short waits and staggered reinforcements](CLASSIC_COUNTERATTACKS.md).
   Gathering riders improved mixed defenses. A lone rider could
   waste the wait. In full games even four riders released at once
   could fail to reach the gun. Trace their movement across town.
2. [Followed the 24 citizens who fought eight spearmen](CLASSIC_WORKER_PURSUIT.md).
   The later groups of eleven and seven came from the same workers.
   Ten died at least 25 tiles from home. Citizens now break off a
   distant chase in Prehistoric and Stone too.
3. Check replacement training at threatened sites, metal access,
   and tower coverage of staffed farm clusters. Test these separately
   from changing the retreat orders.
4. [Tracked small armies after the ten-minute recruitment deadline](CLASSIC_SMALL_ARMIES.md).
   A few riders sometimes met an incoming attack in time to save
   a work site. Waiting at the town centre missed that interception.

## Reproduce the playtest measurements

Use the ordinary log with the same samples. The command exports
numeric aggregates for both players. It never writes the chat.

```bash
p=tools/classic_ai/pilots/recovery
python3 -IB "$p"/playtest_economy.py playtest "$HOME/game-5.log" "$out/game5.csv" \
    --ai 2 --edges 0 20 30 45 55 60 65 70 75 85 90 95 105 120 135
python3 -IB tools/classic_ai/counter_orders.py "$HOME/game-5.log" --seat 2
# For a logging-only replay, each directory must also contain ticks.
python3 -IB tools/classic_ai/counter_orders.py "$new/game.log" --compare "$old/game.log" --seat 2
```

## What is the cost of staying at work?

The [test list](results/classic_fifth_input.csv) covers both seats on
eight maps chosen for heavy withdrawals under the old defense. Each
pair uses the same Prehistoric start, civilization draw and opponent.
Only one seat changes policy. This is a targeted stress test. It is
unsuitable for estimating the frequency of these attacks in random
games.

The [first affected windows](results/classic_fifth_after.csv) start
at the sample immediately before the first order difference. These
are totals over 16 pairs. Short-window income includes refunds.

| During the next 15 minutes | Area retreat | Stay on the job |
| --- | ---: | ---: |
| Income | 115,896 | 121,048 |
| Gold and iron | 32,735 | 34,396 |
| Citizens and boats lost | 99 | 169 |
| Army units lost | 245 | 244 |
| Land workers at the end | 1,565 | 1,565 |
| Army at the end | 526 | 521 |

Income increased in 13 of 16 pairs at both five and fifteen minutes.
At fifteen minutes the mean gain was 322 and the median was 217.5.
By the [last common sample](results/classic_fifth_jobs.csv), up to
150 minutes, confirmed deliveries improved from 1,539,898 to
1,600,859, about 4%. The 8,015 militia selections and 3,078 danger
zone selections disappeared. The mine and hunting route corrections
have their own triggers.

[Combat results](results/classic_fifth_pressure.csv) show why
standing still also needs work. Land citizens killed in combat
rose from 872 to 1,436, up on seven of eight maps. Enemy citizen
deaths rose from 956 to 1,058. Army exchange at list prices fell
from −880 to −24,285. The opponent gained 62,175 in deliveries.
After subtracting unit losses on both sides, the net resource lead
fell from +32,643 to −20,076. The median pair gained 134.5 but the
mean lost 3,295. The [map averages](results/classic_fifth_balances.csv)
split four each way on that measure.

[Extending the two unmatched time limits](results/classic_fifth_finishes.csv)
to a maximum of 300 minutes left three wins, three losses and ten
unresolved games under each policy. The two continuations reproduced
21,088 tick records and 139,639 log events in the original runs.
The [follow-up mine defense](CLASSIC_MINER_DEFENSE.md) keeps the
crew working and adds short dodges for individual miners under
attack. The table above isolates the earlier change to area retreats.
Use the counts `own` and `own0` for nearby troops in this playtest.
The [nearest soldier and arrival fields](CLASSIC_RAID_SUPPORT.md)
only became available in later builds.
The [tower follow-up](CLASSIC_TOWER_DODGE.md) compares small raids
with attacks by six to twenty soldiers. It counts the time bought
and the work other miners finish even if the first miner dies.

## Reproduce the paired games

Use `27927bb664` for the game data, benchmarks and unmodified
Classic opponent. The PGO executable's SHA-256 began `c43b19697b56`.
Use the recovery tools from this report for scoring. Save the
militia script from `d20cc11644`, the change that removed area retreats, as
`$steady`. Start in the benchmark checkout with a new `$out`
directory, the simulator in `$sim`, and the report checkout in
`$report`. The marker at Copper consumes zero extra draws.

```bash
p="$report/tools/classic_ai/pilots/recovery"
pairs="$report/docs/Ai/results/classic_fifth_input.csv"
python3 -IB "$p"/copper_roll.py data/ai/classic_lua/main.lua "$out/rnghome00/main.lua" 0
cp -R "$out/rnghome00" "$out/rngsteadyLabor00"
cp "$steady" "$out/rngsteadyLabor00/militia.lua"
export EE_AI_EXP=deposits,spending
while IFS=, read -r seed seat offset; do
    for policy in rnghome00 rngsteadyLabor00; do
        for horizon in 9000 18000; do
            if [[ $horizon == 18000 && ( $seed != 1959 || $policy != rngsteadyLabor00 ) ]]; then continue; fi
            python3 -IB tools/classic_ai/local_duel.py "$out/$horizon-$seat/$policy/$seed" \
                --random-civ --exe "$sim" --seconds "$horizon" --seed "$seed" \
                --candidate "$out/$policy" --candidate-seat "$seat"
        done
    done
done < <(tail -n +2 "$pairs")
python3 -IB "$p"/copper_counterfire.py "$out"/9000-{1,2} "$pairs" "$out/pressure.csv" \
    --baseline home --trial steadyLabor --modules militia.lua --from-start \
    --longer "$out"/18000-{1,2} --effects "$out/balances.csv"
python3 -IB "$p"/playtest_economy.py matched "$out"/9000-{1,2} "$out/pressure.csv" "$out/jobs.csv"
```
