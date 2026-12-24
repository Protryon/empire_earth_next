# When should the guard stay home?

[Yellow lost a relief force](CLASSIC_GAME_4.md) and also went almost
15 minutes without a military order. Keeping a group at home only helps
if it can protect something there. These experiments separate three
decisions made before a fight from the result of that fight.

* **Did a helpful citizen actually reach the building?** Delaying a
  second repair trip saved citizens in two trials. The more reliable
  check looks for progress on the first trip, and still needs a repeat.
* **Where were the reserves when a raid left?** One party was already
  chasing a Samson outside its home claim. A home contact check missed
  the incident. Applying a pursuit limit to the whole game changed a
  different fight first.
* **Which town called for help?** The threat score can rise as attackers
  move away. Reversing the weighting changed which orders came first
  across the map. The next question is how often reassignment actually
  takes a guard away from the more serious attack.

## Matched trials

Use Prehistoric Low starts with the same map, seat, opponent, PGO
executable and extra Copper draws on each side of a comparison.
[Development recipes](CLASSIC_ROLL_DEVELOPMENT.md) start at the
[mining release](CLASSIC_MINING_LIVE.md). `home` uses that behavior,
`jobpay` lets citizen orders use projected age-payment headroom,
and `postgoal` includes the [outpost check](CLASSIC_FRONTIER_AID.md).
The rows share controls. The 104 pairs cover twelve comparisons on
overlapping maps. An inactive pair contributes zero.

Lead means our resource deposits minus the opponent's, adjusted for
the difference in unit replacement losses. A building loss is tracked
separately. Read the mean and median of the map averages together.
The fourth numeric column removes the single most favorable map and
recalculates the mean. The last two columns are **totals**, measured
at the last shared sample up to 150 minutes. A negative number for our
citizen deaths means fewer land combat deaths.

| Change vs control | Pairs | Mean lead change | Median | Without best map | Our citizen deaths | Our army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| frontbuild vs home | 16 | −1,742 | −2,836 | −3,993 | −146 | +28 |
| frontstore vs home | 16 | −1,855 | −2,747 | −4,403 | −186 | +17 |
| approach vs home | 8 | −833 | +880 | −4,796 | −66 | +55 |
| foreman vs home | 8 | −7,044 | −2,552 | −18,265 | +19 | −94 |
| jobline vs jobpay | 16 | −1,492 | −526 | −4,196 | +22 | +19 |
| townclash vs home | 8 | −6,837 | 0 | −7,978 | 0 | −58 |
| jobclash vs jobpay | 8 | +772 | 0 | −2,227 | −16 | +133 |
| poolcover vs home | 8 | −873 | −52 | −1,164 | +33 | −17 |
| jobcover vs jobpay | 4 | +788 | +788 | 0 | +4 | +18 |
| nearfoe vs postgoal | 4 | −17,350 | −15,020 | −24,519 | +26 | −10 |
| nearguard vs postgoal | 4 | −113 | 0 | −151 | −7 | −28 |
| nearboth vs postgoal | 4 | −10,601 | −5,946 | −14,135 | +9 | +21 |

See the [individual games](results/classic_guard_choice_games.csv),
[paired windows](results/classic_guard_choice_details.csv) and
[aggregate results](results/classic_guard_choice_totals.csv). The
windows cover just the first changed command in each affected pair.
Both players need equal observation times across arms. A sample ending
early is counted in `clipped`. An average in those windows weights each
map with an intervention equally. A total counts the observed differences
directly.

## A second repairer

Tests on 1713–20 used zero and five draws for `frontbuild` and
`frontstore`. Keep one long repair trip in progress for an unfinished
site. The second version also does this for completed buildings except
key drop points. Both saved many citizens. Twenty minutes after the
order they also had more field units and more time working, but so did
the other economy. The median map lost ground.

On zero draws `approach` required the first helper to get closer between
checks. It improved four games, left two unchanged and lost ground on
two. The worst was 1720 at −39,520. On 1718 the lead improved by
26,911 and the extended game was still lost.

The [second draw](results/classic_repair_approach.csv) added five
calls to the shared random stream at Copper on these same eight
maps. Across both draws the mean was −2,137, the median map
−2,478 and the mean without the best map −4,365. The AI lost
100 fewer citizens and the enemy lost 38 fewer. Our army had
43 more units and military exchange improved 10,440. In the
[first twenty minutes](results/classic_repair_intervals.csv)
after the changed order, twelve active pairs had ten fewer
citizen losses, ten fewer buildings lost and 815 extra minutes
of work. A better repair response can coexist with trouble
using the surviving workers. Keep this as a case to follow
through their next job. These maps alone do not support
requiring every repair journey to make steady progress.

`foreman` instead protected an accepted build or resume order from the
idle repair pass in the very same step. It can change a Stone opening.
The first different command must follow that intervention even if
Copper moves. At twenty minutes the seven changed games had 53 more
armed land units and 15 fewer citizen losses, but 16 more building
losses. The final lead fell by 114,227 on 1720. Check the buildings
left without helpers before adopting either repair policy.

## A pursuit can start before the raid

At departure, take a passive snapshot of every member available to the
script. Match replacements from class upgrades. Across
[111 departures](results/classic_guard_launch.csv), 2,916 troops
were listed, three had no direct snapshot and 14 changed identity
through a verified swap. The sample covers `home` on 1719, 1722,
1723 and 1728 and `jobpay` on 1715 and 1720, with zero and five draws.

At 5,361,308 ms on 1720 with five draws, 17 of 18 departing soldiers
were already attacking the same Samson. Their center was 30.4 tiles
from home. They landed one hit, fled after 4.104 seconds and lost
five soldiers. `jobline` tries to leave soldiers fighting within
24 tiles of home in place. `townclash` and `jobclash` also check
for an armed enemy within six tiles of the departing group's center
inside the home radius. Those are checks on 1713–20, both draws
for `jobline` and zero for the other two.

The [single encounter](results/classic_guard_encounter.csv) restricts a
pursuit boundary to the lead-up to that departure, 5,297,696–5,361,308 ms.
The first change at 5,331,554 ms stopped ten soldiers. The subsequent
party scored 15 hits and lost three. The final lead improved by 4,876
and 50 fewer citizens died. The window was selected by looking at
the failure. It is useful for explaining the missed intervention.
It cannot estimate the benefit of a general rule.

For a general test, skip pursuits into known tower range beyond the
claim unless a worker is directly threatened. Use `poolcover` on
1719, 1720, 1723 and 1728, and `jobcover` on 1715 and 1720, both
draws. On the latter only one map provided the gain. Look for
already engaged parties and where their targets are headed before
delaying all departures near home.

## Town selection

The three distance tests use 1715, 1719, 1720 and 1728 at zero
draws. Decrease the extra weight with squared distance from our
town boundary for enemies, friendly support, or both. Keep the
inside contribution and outer cutoffs. Only the friendly change
had three inactive pairs. With the enemy change, military exchange
improved by 9,475 in total while both the mean and median lead fell
sharply. This cost is large enough to first trace the calls and the
situation at each end.

## Reproduce

Use `tools/classic_ai/pilots/recovery` as `p` and the mined pilot
bank as `bank`. Generate `games.csv` for each comparison using
`copper_frontier.py` for `foreman`, `copper_decisions.py` for
repair trips, `copper_dispatch.py` for raids and `copper_guarding.py`
for tower and distance tests. Keep the two control scripts for
the different job budgets separate. For instance, with `out` set
to a new working directory and the prepared games available, run

```bash
python3 -I "$p/copper_pursuit.py" "$bank" "$out/home" home 1719 1722 1723 1728
python3 -I "$p/copper_pursuit.py" "$bank" "$out/jobs" jobpay 1715 1720
python3 -I "$p/copper_guarding.py" "$bank" "$out/near" nearfoe 1715 1719 1720 1728
for reader in after forces
do
  python3 -I "$p/copper_$reader.py" "$bank" "$out/near/games.csv" nearfoe \
    --reference postgoal --minutes 2 10 20 > "$out/near/$reader.csv"
done
python3 -I "$p/copper_pressure_results.py" "$out/summary" home approach "$out/approach"
python3 -I "$p/copper_pressure_results.py" "$out/distance" postgoal nearfoe "$out/near"
```

The `approach` example assumes its three input tables are already
present. The last reader accepts multiple nonoverlapping directories
for a single control and trial. It checks the two policy names,
map balance, matching clocks and both sets of windows.

## Keeping a fighting guard at home

The `brace` pilot checks a transfer at the point an outpost asks
for troops. From Copper, in a normal game, keep the selected group
if all of these are true.

* The group is defending and fighting inside the home claim.
* An armed enemy soldier is visible inside that claim.
* The request is for our own town outside the claim. No armed
  enemy soldier is visible within the town's guard radius.

Skip the alternative counterattack on that call too. This leaves
the group in the local fight. It says nothing about a quiet patrol
outside the claim or about aid to allies.

Use the same [outpost rule](CLASSIC_FRONTIER_AID.md) in each
game. For seeds 1713–1728, one seat per map, with zero or five
extra draws at Copper, the [32 pairs](results/classic_guard_brace_games.csv)
contain [nine refusals](results/classic_guard_brace_events.csv).
They change orders in just two games, both without extra draws.
Eight refusals are requests in the same 1728 game.

| First changed transfer | Members | Own citizen deaths | Enemy citizen deaths | Army | Military exchange | Delivery lead | Raids sent |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1714, 90:53 | 12 | +2 | 0 | +23 | +345 | +5,641 | −7 |
| 1728, 145:18 | 8 | −2 | −1 | −10 | +675 | +701 | −1 |

The last six columns compare each changed pair at the common
sample. Both games in each pair reached 150 minutes. Mean delivery
lead across all 32 pairs increased by 198, with zero median map.
In the [first 20 minutes](results/classic_guard_brace_after.csv)
on 1714, our citizen losses stayed the same. The enemy lost six
fewer citizens and six fewer buildings, and delivered 3,620 more
resources. On 1728 there were only 282 seconds of follow-up. The
[force history](results/classic_guard_brace_forces.csv) shows the
same short window for its 10 and 20 minute rows. Count that once.

Keep this as a candidate for an active home fight. It protected two
citizens on one map. On the other, the later economic gain came
after a loss of offensive pressure. These two opportunities do
not establish that each ordinary request should be refused.

Use the [response pilots](CLASSIC_ROLL_DEVELOPMENT.md#reproduce-the-response-pilots)
to prepare both scripts at `d0bfe824d1`, then run the following
on the bank with both offsets.

```bash
python3 -I "$p/copper_guarding.py" "$bank" "$out/brace" brace {1713..1728} --offsets 0 5
for reader in after forces; do
    python3 -I "$p/copper_$reader.py" "$bank" "$out/brace/games.csv" brace \
        --reference postgoal --minutes 2 10 20 > "$out/brace/$reader.csv"
done
```
