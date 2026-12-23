# Which close Classic decisions survive four different rolls?

**Test the early defense call on fresh maps.** It had the
best average and worst-roll results of the three candidates,
and fewer farms and granaries were lost. Most of its active
maps still had a worse score on average. The two other ideas
had real benefits for the workers doing the job. Both also
had substantial costs elsewhere.

We [rechecked the training receipts](CLASSIC_DOCK_COSTS.md#other-counts)
after finding a second Bowman ID. Four values for 1235 P2
at zero extra draws changed from zero to four. Neither
the scores nor any ranking changed.

We repeated the [registered comparison](CLASSIC_ROLL_DEVELOPMENT.md#second-independent-comparison)
with hospital Classic on both sides, changing one seat.
The 16 consecutive maps, 1225–1240, each use offsets 0,
1, 5 and 10 after reaching Copper. All 256 games started in
Prehistoric. For each rule, average the four differences on
each map, then average the 16 maps. Count 16 independent
maps throughout.

## How much did the extra rolls matter?

The score is our worker deliveries less the list price of
workers, military and support lost, minus the same balance
for the opponent. Positive changes favor the experiment.
The weak-game column compares the two policies' worst scores
on each map. The weakest offset can differ between policies.
The [full results](results/classic_roll_panel_spread.csv)
include 10,000 resamples of whole maps and the results of
leaving out each map in turn.

| Change | Changed orders / 64 | Offset zero | All four | Descriptive 95% interval | Weak games | Maps with both signs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Survey for a third mine | 15 | +167 | −1,019 | −4,453 to +1,766 | −2,882 | 2 |
| Call guards for a large raid | 40 | −169 | +1,559 | −2,952 to +7,376 | +1,595 | 7 |
| Delay a long wall repair | 22 | −4,247 | +15 | −1,339 to +1,293 | −154 | 7 |

The point estimates changed sign in all three cases. The
intervals include zero in all three. With the guard call,
five maps gained, eight lost and three were unchanged.
The median map lost 949. Omitting one map at a time gives a
mean change anywhere from −645 to +2,535. The [next test](CLASSIC_ROLL_PROTOCOL.md#frozen-defense-confirmation-on-12411256)
uses both seats. It keeps this rule unchanged.

### What changed during play?

Totals over 64 games per policy at the last common sample
on each map. The [game records](results/classic_roll_panel_games.csv)
use land workers and count combat deaths of citizens. Military
exchange is enemy losses less own losses at list prices.

| Measure | Control | Survey | Call | Delay |
| --- | ---: | ---: | ---: | ---: |
| Reached Bronze by sample | 50 | 51 | 51 | 50 |
| Citizen deaths | 3,449 | 3,311 | 3,319 | 3,518 |
| Military losses | 10,109 | 10,186 | 9,983 | 9,894 |
| Land workers left | 7,927 | 7,911 | 8,032 | 7,851 |
| Army left | 3,002 | 2,755 | 2,996 | 2,911 |
| Buildings lost | 2,441 | 2,418 | 2,161 | 2,476 |
| Own deposits | 5,907,014 | 5,880,279 | 5,884,531 | 5,937,426 |
| Enemy deposits | 5,894,142 | 5,935,924 | 5,807,582 | 5,917,337 |
| Military exchange | +73,115 | +76,425 | +68,005 | +83,310 |

The [paired records](results/classic_roll_panel_pairs.csv)
also use the last common sample of each experiment and its
control across all four offsets. In this panel that gave
the same horizon for all three comparisons, so the
[replacement table](results/classic_roll_panel_later.csv)
has just the header. On 1234 P2 all games ended before Copper.
The full replays matched there, and all other unchanged trials
had to match all ticks and gameplay events after removing any
passive repair receipts.

### Defense call

Use [the earlier approach rule](CLASSIC_LARGE_RAIDS.md)
when at least six visible enemy soldiers approach a crew.
Give the existing siege response precedence. Require too few
guards already nearby and at least three reachable responders.
The experiment recorded 342 calls across 40 changed games.

In the first two minutes after the first changed command,
citizen deaths rose from 39 to 44. Over ten minutes they fell
from 160 to 138. The opponent's raid launches in that window
fell from 62 to 59 and deaths among its citizens fell from 78
to 77. The comparison on 1227 P2 with ten extra draws had
only 1.53 minutes of follow-up at the common sample.

Using only offset zero suggested **6.75 more** citizen deaths
per game. The four-roll average showed **2.03 fewer**, with
11.75 fewer in each map's worst roll on average. The worst
workforce was 5.13 larger on average. The army lost fewer
units but the exchange in resource costs got worse.

[Building removals](results/classic_roll_panel_structures.csv)
include foundations and removals with no opposing player
recorded as the last attacker. Of the 280 fewer removals,
250 had the opponent recorded. Those losses of farms and
granaries fell from 1,331 to 1,146, guard and priest towers
from 96 to 77, and walls and gates from 142 to 140. Completed
buildings other than walls and gates fell from 1,256 to
1,120 losses in that category. A difference in how much gets
built can change how much gets lost. Both policies finished
these samples with the same total of 7,531 buildings.

### Finding iron

[The survey](CLASSIC_ROLL_REFINEMENTS.md) checks demand and
the number of miners assigned. During the first half hour
of Copper, shortened at the common cutoff, new iron sites
reported rose from 37 to 44, and newly reported sites that
reached full staffing rose from 10 to 15. Iron received rose
from 156,114 to 158,024. Gold fell from 173,824 to 171,455.
Among 56 pairs observed to minute 90, three fully staffed
iron sites appeared in the same report in 36 → 38 games.
For gold it was 49 → 46.

Two maps explain why a count of orders can mislead.

* **1238 P2.** All four survey games brought six workers
  to iron site 308 at (78,75). None of the controls brought
  a newly reported iron site to full staffing in the opening
  half hour of Copper. On five draws, the original crew at
  (69,54) was already under pressure. The explorer went to
  (76,76). The AI reported site 308 at minute 57.02 and
  six workers there at 59.01. Across the four rolls the
  delay from first report to full staffing varied from
  0.49 to 3.49 minutes. Another unit can also reveal a
  deposit. The [site associations](results/classic_roll_panel_sites.csv)
  require a first report within eight tiles of a survey
  destination and three minutes of the order.
* **1237 P1.** The dog made nine surveys across four rolls.
  Every next recorded order was a solo move back to the
  starting position from the army group update. The dog
  was still in the army pool. A [passive trace](../../tools/classic_ai/pilots/recovery/roll-pooltrace.patch)
  brackets that update. All four runs and one on 1238 P2
  matched the original ticks and events after removing the
  extra prints. [Survey orders](results/classic_roll_panel_orders.csv)
  use the command's resolved ID because an upgraded scout
  can still be known by its old number. Test the
  [handoff](CLASSIC_SCOUT_HANDOFF.md) on its own before
  adding a route change.

Across **all** 64 games the survey gained only 4,901 iron
and lost 4,459 gold. The army at the common sample was
smaller by 247. Preserve the good site-finding case for
development.

### The cost of waiting on a wall

[The repair audit](results/classic_roll_panel_walls.csv)
compares the 22 changed pairs. Every first disputed job
was accepted by the control. We replayed those 22 controls
with a passive observer, checking every tick and event.
The [attribution rule](CLASSIC_REPAIR_CREWS.md) associates
a casualty with the last accepted assignment before contact
or a related recall. It cannot establish what caused the death.

| Measure | Control | Delay |
| --- | ---: | ---: |
| Accepted wall trips | 456 | 227 |
| Trips under fire | 261 | 4 |
| Deaths linked to repairs | 113 | 14 |
| Other citizen deaths | 1,332 | 1,500 |
| First disputed wall lost | 8 | 12 |

The effect on repair crews repeated across three sets of
maps. The effect on other citizens did not. On 1238 with
five extra draws the first wall fell 331 seconds earlier.
Review nearby workers and whether the crew can finish a
useful repair before the breach. The earlier woodcutter
experiment found no eligible alternative in 17 games.

## Outcomes

The control and the call each had eight wins, seven losses
and 49 unresolved games at 150 minutes. Survey had six wins
and six losses, delay eight wins and eight losses.
[Four verified extensions](results/classic_roll_panel_extensions.csv)
resolved every one-sided timeout. On 1228 the survey lost
at 152.45 minutes and a control paired with the repair
delay lost at 151.18. The two surveys on 1231 won at
179.83 and 189.69. After those extensions no pair differed
in its win, loss or unresolved classification. The same
control remains unresolved in the comparisons where both
sides reached 150 minutes without a decision.

## Reproduce

Use the [first screen setup](CLASSIC_ROLL_SCREEN.md#reproduction)
to create the frozen overlays. Run the following in the same
Bash session. The observers add five games to trace explorers
and 22 to trace repairs. Including the four continuations
gives 287 games.

```bash
campaign_arm third explore all roll-clear roll-third
bank=$work/bank
panel=$work/panel
summary=$work/summary
for n in {1225..1240}; do
    seat=$((1 + n % 4 / 2))
    for arm in home third call hold; do
        for off in 00 01 05 10; do
            run_game "$bank" "rng$arm$off" "$n" "$seat" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$panel" {1225..1240} \
    --arm home --arm third:explore --arm call:militia --arm hold:civ --versus home
extend() {
    python3 -I "$p/copper_outcomes.py" "$work/bank_long" \
        --pair "$bank" "$panel/games.csv" home third \
        --pair "$bank" "$panel/games.csv" home call \
        --pair "$bank" "$panel/games.csv" home hold "$@"
}
extend --plan >"$panel/plan"
while read -r n seat off arm; do
    run_game "$work/bank_long" "rng$arm$(printf '%02d' "$off")" "$n" "$seat" 18000
done <"$panel/plan"
extend >"$panel/extensions.csv"
python3 -I "$p/copper_panel.py" repairs "$panel" "$panel/trips.csv" >"$panel/repairs"
while read -r n seat off; do
    run_game "$bank" "rngwatch$(printf '%02d' "$off")" "$n" "$seat" 9000
done <"$panel/repairs"
python3 -I "$p/copper_panel.py" combine "$summary" "$panel" \
    --versus home --changes third call hold --finish
python3 -I "$p/copper_walls.py" "$bank" "$panel/trips.csv" >"$summary/walls.csv"
python3 -I "$p/copper_structures.py" "$bank" "$summary/games.csv" "$summary/structures.csv"
campaign_arm pooltrace army all roll-pooltrace
for off in 00 01 05 10; do
    cp -R "$scripts/rngthird$off" "$scripts/rngretrieval$off"
    cp "$scripts/rngpooltrace$off/army.lua" "$scripts/rngretrieval$off/"
    run_game "$bank" "rngretrieval$off" 1237 1 9000
done
run_game "$bank" rngretrieval05 1238 2 9000
python3 -I "$p/copper_routes.py" "$bank" "$summary/games.csv" "$summary" \
    --watch 1237 0 --watch 1237 1 --watch 1237 5 --watch 1237 10 --watch 1238 5
for table in games later pairs spread extensions walls structures orders sites; do
    cmp "$summary/$table.csv" "docs/Ai/results/classic_roll_panel_$table.csv"
done
```
