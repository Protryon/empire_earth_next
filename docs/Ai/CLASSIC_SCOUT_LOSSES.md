# When idle citizens keep scouting into towers

Opening a [blocked road on 2953](CLASSIC_TOWN_TRAFFIC.md#the-crossing-on-2953)
made it easier to leave town. It also exposed a costly fallback.
When Classic could find no job it sent an idle worker exploring.
More workers kept heading into the same danger. In the three-hour control
121 of the 144 land citizens killed in combat had an exploration
order before contact. A guard tower killed 72 of those 121.

The problem was concentrated. Out of 3,115 deaths on 40 maps, 163
followed exploration. This one map accounts for 121. The
[16 additional maps](CLASSIC_FRESH_STRATEGY.md#the-fresh-openings)
added seven. Suppressing useful exploration across all towns for the
sake of one bad route would be a poor trade.

## Which losses to count

A worker can get a new order **during** a fight. For example, on
2948 the last order before death was exploration for 24 citizens.
Checking the last accepted order before contact reduces that count
to 13. Even that is an approximation. The AI can assign a worker who
was standing in a dangerous area before the first hit.

The strategy now watches successful fallback departures from Copper
onwards, using the existing land economy that trains for available jobs.
The watch starts only away from known danger and enemy influence.
Two of these citizens dying to attackers within 90 seconds pause
**new fallback trips** for ten minutes. Further losses close together
can extend the pause. The AI keeps checking for real jobs first.
A scout dog, an existing expedition, a reassignment to gather or a
request for a building crew can still proceed.

A watched trip lasts at most five minutes. A worker on an exploration
order can report movement between destinations. An audit on 2953
found 11 of the first 13 casualties had already been removed from the
watch when their action changed to movement. Keep the departure time
through this transition. Clear the watch on an accepted assignment,
a change of occupation, entering a building, conversion, disappearance
or death. A lethal first hit still counts. Only IDs and times survive
in the save.

## Six selected maps

The [scores](results/classic_scout_options.csv),
[orders before injury](results/classic_scout_options_orders.csv) and
[workforce samples](results/classic_scout_options_work.csv) use the same
six maps. All 42 games ran to the three-hour limit. The first two
columns count deaths across the six towns. The resource and military
columns give mean and median changes per map. The adjusted exchange
accounts for both sides' deposits.

| Rule | Citizen deaths | Exploring before contact | Net resource lead | Adjusted military exchange |
|---|---:|---:|---:|---:|
| Existing fallback | 743 | 144 | — | — |
| Disable new fallback trips | 536 | 0 | −17,111 / −7,909 | −8,002 / −7,389 |
| One worker reporting exploration | 554 | 36 | −8,190 / −9,603 | −6,386 / −5,779 |
| Pause after two workers take visible hits | 735 | 133 | −346 / 0 | +188 / 0 |
| Count deaths while reporting exploration | 628 | 106 | +1,131 / 0 | −938 / −233 |
| Keep watching through movement | 525 | 50 | −6,400 / 0 | −3,896 / −181 |
| Watch only departures away from danger | 664 | 55 | +954 / 0 | −318 / 0 |

On 2938, counting departures in dangerous areas lost 49,634 net
resources and two epochs. On the same map, disabling new trips lost
66,647. Watching only departures away from danger left the simulation
unchanged there and on four other maps. The difference on 2953
amounted to 79 fewer deaths, 2,739 more deposits, nine more workers
and 39 more soldiers at the limit. In the last half hour average idle
citizens went from 0.33 to 12.18 while the number working stayed
at 133.2. Finding new jobs for those workers is a separate question.

## Repeating the first pause

The second qualifying death came at 7,160,912 ms on 2953. Repeat
that decision with one, five and ten extra draws from the tested
player's Lua stream on both policies. The [prefix checks](results/classic_scout_checks.csv)
show the same 8,392 checks before the intervention. Each pair shared
8,436 checks before outcomes began to diverge. All eight games reached
180 minutes. These repetitions measure sensitivity on one map.

| Extra draws | Deaths | Exploring before contact | Our deposits | Net lead | Raw exchange | Adjusted exchange |
|---|---:|---:|---:|---:|---:|---:|
| None | 144 → 65 | 121 → 32 | +2,739 | +5,721 | −1,655 | −1,906 |
| One | 129 → 58 | 92 → 32 | +1,479 | −9,156 | +4,915 | +4,670 |
| Five | 146 → 51 | 110 → 25 | −524 | +11,050 | −6,950 | −5,329 |
| Ten | 154 → 58 | 106 → 33 | −1,897 | −7,043 | −20 | −712 |

The [additional scores](results/classic_scout_draws.csv) and
[command audit](results/classic_scout_draw_orders.csv) give a mean
reduction of 85.25 citizen deaths over all four comparisons, with a
median of 87. The change in net resources was +143 mean and −661
median. Raw military exchange fell by 928 mean and 838 median.
Income-adjusted exchange fell by 819 mean and 1,309 median.

The reason for keeping the change is the immediate impact on replacement
workers. The [timeline](results/classic_scout_after_loss.csv) counts
deaths after the triggering event. By minute 130, workers sent to
explore after that event accounted for 7, 12, 17 and 11 deaths in
the controls and zero in each trial. New losses recurred when
scouting reopened. At minute 180 the same counts were 116, 87, 105
and 101 before and 27, 27, 20 and 28 after. The number of surviving
workers had a median change of zero. The older AI could replace its
losses. This prevents repeated trips into fire without claiming a
general improvement in victories.

## Reproduction

Use the same PGO build, seat assignment and opponent as the
[48-map study](CLASSIC_FRESH_STRATEGY.md#replay). The controls are
`gateactual`. All games used 10,800 seconds. The High seeds are 2942
and 2948. Use Low for 2938, 2939, 2947 and 2953. The comparison
tables retain the identical baseline row only once per map.

Start at `7a4ffa8308` for each independent patch in
[the campaign directory](../../tools/classic_ai/pilots/campaign).

| Patch | Start from | Behavior |
|---|---|---|
| `workreserve` | Control | Stop the fallback after reaching Copper |
| `soloscout` | Control | Limit the number reporting exploration |
| `scoutpause` | Control | Respond to two hits on different workers |
| `scoutfallen` | Control | Remember a successful departure until the action changes |
| `scoutdiag` | `scoutfallen` | Log which worker left the watch and why |
| `scouttrail` | `scoutfallen` | Retain the watch through intermediate moves |
| `scoutsafe` | `scouttrail` | Exclude departures near danger |
| `goscout1` / `waitscout1` | `scoutsafe` | Advance the random stream, then continue or pause |

Change both the draw count and the printed count for the five and ten
draw tests. Use the [score and audit commands](CLASSIC_TOWN_TRAFFIC.md#reproducing-the-comparison)
on each pair. For the timeline, keep the casualties in
`worker_orders.order_summary` with `per_death=True`. Compare the time
of death and the time of the last exploration command before contact
to the pause time separately. The income column starts at the regular
119-minute sample.

The default handles the decision in [dispatch.lua](../../data/ai/classic_lua/dispatch.lua).
It also clears departures immediately after an accepted crew order
or a conversion and checks the trip age even between workforce scans.
The [dispatch checks](../../tools/classic_ai/dispatch_tests.lua) cover
the pause, expiry, rejected orders and reassignment. The
[home checks](../../tools/classic_ai/home_tests.lua) exercise the dog
during a pause.
