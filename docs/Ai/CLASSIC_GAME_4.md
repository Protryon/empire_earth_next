# Why Yellow stopped attacking in game four

**Yellow lost three land forces while saving for the first Atomic
epoch.** It went 14:48 between military orders. One group of 34
was cut down trying to attack the human town. Two groups, first
27 and then 21 strong, received aid orders to the same abandoned
barracks foundation. The second left after nearly ten minutes
at home. Both eventually lost everyone.

See [the change to outpost defense](CLASSIC_FRONTIER_AID.md) for
the new dispatch rule, its limits and eleven replays of a similar
decision. [Replacement trials](CLASSIC_PRESSURE_PILOTS.md) address
the separate problem of keeping up military production. The
[wall and tower analysis](CLASSIC_GAME_4_WALLS.md) follows the
casualties near Blue's gate and the idle siege factory.

The Continental game used seed 745945081. The human played Blue
(p1), Classic played Red (p2) and Yellow (p3). Red and Yellow also
fought one another. The log shows ten Yellow raids against Red and
eleven against Blue. Blue and Red both killed Yellow units. Treat
this as a three-player case when interpreting the economy and
the targets. The ordinary playtest log establishes the sequence
of events. A different choice could also have changed the war.
Keep private chat and the raw log local.

## What happened to the army

Times are elapsed simulation minutes and seconds. The army count
here is the AI's `next.view` count of armed land units.
The game's broader `sample army` count includes other units.
For example, around minute 180 the two counts are 3 and 20.

| Time | What the AI did |
| --- | --- |
| 160:00 | Yellow reached Industrial. Blue reached it around 173:30. |
| 161:58 | Yellow ordered barracks 50348276 at the remote outpost. Worker 50340216 then received a repair order to 50347671 in the very same step. The worker died 38.76 seconds later. |
| 162:09 | Group 51 left with 27 troops for a cluster anchored by a stable. The stable fell at 162:25. The town center became the next anchor. |
| 164:01 | The town center fell. Just 2.622 seconds later the same 27 troops were assigned to the remaining barracks foundation. The group disappeared by 167:19 with 27 losses. |
| 164:26 | Last accepted Grenadier order before saving. Yellow still had 74 armed land units at the next sample. |
| 164:32 | Yellow requested Atomic WWI. Classic reserved 5,808 food, 2,904 gold and 2,904 iron. Available stock was only 1,108 food, 130 gold and 35 iron. |
| 165:48 | Group 54 had 34 units attacking toward (107, 52). Only two were left at 167:30. |
| 165:53 | In parallel the last raid sent 24 toward (92, 103). It fled at 167:04 and returned 21 to the pool at 167:51. |
| 168:00–177:00 | There were 22 armed land units. Group 63 had 21 of them defending home at (39, 87). |
| 177:22 | Group 63 got an aid task at (104, 93), 65 tiles from home. The sole remaining Yellow building logged there was that barracks foundation. |
| 178:10–178:41 | Yellow lost 19 Grenadiers and a Dragoon to Blue Grenadiers and artillery. Nineteen fell before 178:35. The group reported 20 losses by 179:00 and all 21 by 181:13, after changing task. |
| 179:15 | The first new military orders were two cavalry. More cavalry followed at 179:36. No second raid followed. |
| 180:03 | Yellow paid for the epoch. The first new Grenadier order came ten seconds later. |
| 181:30 | The first Yellow sample in Atomic WWI showed only four armed land units in the AI view. Blue reached the same epoch around 185:00. |

There were **54 accepted citizen orders, no other training
orders and no military refusals** between 164:26.987 and
179:15.503. The first 14:43.386 of the saving period had no military
order. Yellow accepted 68 citizen orders and four cavalry orders
over the entire 15:31.608 wait to pay. The military requests
in the demand ledger rose while the army was falling. The
full reserve and the ordinary emergency rule explain the pattern.
The latter requires fewer than eight land troops, a stronger
nearby threat and a resource still over three income samples
short. It cannot help while 22 troops are holding at home.
The stock log alone cannot identify every missed purchase.

**Receipt check.** A successful training command can put only part
of its requested batch in the queue. The engine [records queue
growth](../../crates/ee_sim/src/ai/units_bind/orders.rs) as `n`
and the requested quantity as `b`. In the long replay of map 1889
at 12,626,927 ms, player two requested two Longswords and paid
for one. The [reports](../../tools/classic_ai/pilots/recovery/training_receipt.py)
count the one paid unit. Red and Yellow had no partial batches in
game four. The 54 citizen orders in the military gap still account
for exactly 54 citizens.

The previous saving period had an 8:20 pause in nonworker
training. The armed count went from 100 to 22 in the samples
inside that gap. Yellow rebuilt after paying. It was much harder
to repeat that recovery during the final invasion.

## Were all the farms empty?

At 176:00 there were 82 staffed completed fields. Here are the
samples closest to the observation at 180:41. A staffed field
has an assigned worker. The record does not guarantee the
worker is standing on the plot or delivering food. The empty
categories are mutually exclusive.

| Time | Staffed | Free | Recent danger | Nearby enemy |
| --- | ---: | ---: | ---: | ---: |
| 179:30 | 53 | 7 | 2 | 28 |
| 180:00 | 55 | 3 | 5 | 26 |
| 180:30 | 46 | 0 | 23 | 8 |
| 181:00 | 36 | 7 | 31 | 2 |

This supports local abandonment during the attack. It also
explains why whole stretches of farms could look empty while
other areas were still staffed. At 180:00 the stock held 7,102
food. The first aid order to the empty site and most of the gap
in production preceded this loss of farm assignments.

## Other observations

* Red trained 12 Priests at a listed 50 food and 125 gold each.
  All 12 died. Eight were moving, two had no goal, and two had
  attack goals when killed. No explicit conversion orders appeared.
  The normal log does not establish the number of automatic
  conversions. See the [controlled tests](CLASSIC_TEMPLE_DEFENSE.md)
  with ownership tracking.
* Red and Yellow sent their dogs straight into Explore 30.738
  and 31.250 seconds into the game. Both died to enemy towers
  over 55 tiles from home. Yellow's died at 16:26. The prior
  [24-tile survey](CLASSIC_SCOUT_ROUTE.md) found the same number
  of local mines and staffed fewer. A shorter survey that stops
  when a useful home supply is known is a different test.
* The log ends at 197:24 during building and unit teardown with a
  graphics-table assertion. The barracks still had one hit point
  and was unfinished. Use the teardown to identify the site.
  Exclude those removals from combat losses and conclusions about
  the final result. Fishing boats stopping, formation behavior,
  the frigate path and teardown need separate engine investigation.

## How often does the pressure gap appear?

Check the 32 unmodified 150-minute mining-build games on 1713–28
with 0 and 5 extra Copper draws. Use the final request per age,
including unpaid attempts, and require a land army sample inside
the gap. This excludes 316 superseded requests in that build,
[since addressed](CLASSIC_AI_CAMPAIGN.md#one-request-while-saving-for-the-next-age). The repeated
draws are related observations on 16 maps.

| Saving for | Attempts | Gap ≥5 min | Also started with ≥16 and ended at half or less |
| --- | ---: | ---: | ---: |
| Bronze | 29 | 28 | 10 |
| Dark | 26 | 25 | 8 |
| Middle | 21 | 20 | 7 |
| Renaissance | 19 | 17 | 5 |
| Imperial | 13 | 7 | 1 |
| Industrial | 4 | 1 | 0 |
| Total | 112 | 98 | 31 |

For each request measure the longest period without a successful
nonworker train order, clipped to the saving window. Compare
the first and last AI army samples inside that period. This
measures exposure. Troop deaths, the player's attacks and the
changing cost of replacements all affect the outcome.

There were also 207 cases of a single builder or repairer
getting a second, different order in the same step. A later
repair accounted for 140. Of those, 37 followed a new build.
There were 103 aid assignments. Only two could be matched to
a later loss of an unfinished site by ID or exact coordinates.
A surviving structure has no corresponding destruction record.
The logged counts cannot tell us how many destinations were
safe or how many arrivals saved a town.

## Reproduction

Use [playtest_pressure.py](../../tools/classic_ai/pilots/recovery/playtest_pressure.py)
on the ordinary playtest log. The training table counts
nonworker orders including support and ships. It excludes
fishing boats. Same-step conflicts require two accepted
single-worker receipts. The group report links a task by
coordinates only if a single matching site is lost later.
Group losses follow the force after the order and may include
subsequent fights. Cross-check the group reports and the
destruction records before interpreting them.

```bash
p=tools/classic_ai/pilots/recovery
for player in 2 3; do
    for table in saving orders aid; do
        python3 -I "$p/playtest_pressure.py" ~/game-4.log --player "$player" --show "$table"
    done
done
python3 -I tools/game_log.py ~/game-4.log --every 0.5 --fields --attacks
```

For the self-play check set `bank` to the folder containing the
two offset controls described in the
[registered trials](CLASSIC_ROLL_DEVELOPMENT.md).
The helper reads the same seat as the game runner.

```bash
python3 -I - "$p" "$bank" <<'PY'
from pathlib import Path
from collections import Counter
import sys
sys.path.insert(0, sys.argv[1])
import playtest_pressure as pp
names, totals = pp.priority.units(), Counter()
for seed in range(1713, 1729):
    for offset in ("00", "05"):
        lines = list(pp.game_log.path_lines(Path(sys.argv[2])/("rnghome"+offset)/str(seed)/"game.log"))
        seat = 1 + seed%4//2
        for r in pp.training_gaps(lines, seat, names):
            if r["epoch"] < 3 or r["reason"] == "retry" or not r["gap_samples"]:
                continue
            n = r["epoch"]
            totals[n, "seen"] += 1
            if r["gap_ms"] >= 300000:
                totals[n, "gap"] += 1
                if r["gap_start_army"] >= 16 and 2*r["gap_end_army"] <= r["gap_start_army"]:
                    totals[n, "half"] += 1
        for r in pp.construction_orders(lines, seat):
            totals[r["previous"], r["next"]] += 1
        for r in pp.aid(lines, seat):
            totals["aid", r["built_at_loss"]] += 1
print(totals)
PY
```
