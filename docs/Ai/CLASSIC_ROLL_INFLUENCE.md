# How often does one game change the decision?

**One match rarely explains an unfavorable economic average. Citizen
losses are much more sensitive.** Across the published multi-draw
comparisons through `09fffe0cfc`, two of ten negative economic
averages turn positive if we remove one matched pair. Six of
eleven increases in citizen deaths turn into decreases. This
also works in the other direction. Removing one pair turns
four of eleven economic gains into losses.

| Across 25 strategies | Favorable | Tied | Unfavorable | Unfavorable becomes favorable without one pair | Without one map |
| --- | ---: | ---: | ---: | ---: | ---: |
| Delivery lead after unit losses | 11 | 4 | 10 | 2 | 3 |
| Citizens killed by the opponent | 10 | 4 | 11 | 6 | 7 |

## How many did we actually set aside?

The [18 source tables](results/classic_roll_influence_sources.csv)
contain 1,136 distinct comparisons of a policy with its
baseline. Several reuse the same controls. Count each rule once.
A reversal shows sensitivity. The earlier decision can also rest on
a change in age timing, an empty army, failure to reach the target
or a loss in a later test.

Of the ten negative economic means, the [substitute defender](CLASSIC_SUBSTITUTES.md)
was already getting another test. Of the other nine, only
[delayed wall repair](CLASSIC_ROLL_PANEL.md#the-cost-of-waiting-on-a-wall)
turned positive when we removed one pair. Removing a whole map also
reversed the result for [the local survey](CLASSIC_ROLL_PANEL.md#finding-iron).
The wall rule kept workers away from attacks, but other citizens
died more often and the wall sometimes fell earlier. The survey
brought new iron crews to work on some maps and sent the scout
back to its army group on another. Both have a direct benefit
worth checking again.

Among the eleven increases in citizen deaths, the longer
[fishing launch delay](CLASSIC_DOCK_OPPOSITE.md) had already shipped
on evidence from other coasts. Of the remaining ten, five reversed
after removing one pair. These were [miner targeting](CLASSIC_MINER_RAIDS.md),
delayed wall repairs, [Horsemen](CLASSIC_ROLL_STRATEGIES.md),
[limiting replacement costs](CLASSIC_EMERGENCY_TRAINING.md) and
[remembering withdrawals](CLASSIC_RETREAT_FRESH.md). Miner targeting
left kills at the mines unchanged, and remembering withdrawals
increased actual changes of direction. A better aggregate after
removing a game does not resolve either problem.

## What a typical game says

Positive balance is good. Negative citizen deaths are good.
The table shows changes per game. The map median uses the means
of the maps. The last median in each group covers pairs where
the policy had an opportunity to change the outcome. Counts
for the favorite unit use a different recorded choice. Other
entries use a different order before the cutoff.

| Rule | Active pairs | Balance mean | Median map | Median active | Deaths mean | Median map | Median active |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Limit replacement cost to half the income | 27/32 | +1,151 | +1,588.5 | +1,950 | +0.66 | −1.625 | −3 |
| Drop a covered target if its tower is vulnerable | 16/32 | +662 | +846.5 | +158 | −3.72 | −2 | −1 |
| Prefer Horsemen | 13/16 | +11,019 | +4,070.5 | +1,232 | +3.25 | +9 | +12 |
| Wait to repair under fire | 27/88 | −247 | 0 | −189 | +0.18 | 0 | +1 |
| Explore for a third mine | 16/88 | −709 | 0 | +1,027 | −1.49 | 0 | −3 |
| Pay for mining research | 58/64 | +5,213 | +1,805 | +3,534.5 | −0.34 | −0.25 | 0 |

The median of **all paired balance changes** was zero for
21 strategies. The median map was zero for 13. An active-only
median answers how things went when the rule changed something.
It cannot tell us how often the benefit will matter. That is why
the inactive results remain in the overall average and median.

## What to recheck first

1. **Income-limited training.** Withdrawing 1549 P1 at five
   draws turns +0.66 citizen deaths into −0.50. The economic
   gain survives any one pair removal. [The army](CLASSIC_EMERGENCY_TRAINING.md#where-did-the-gain-go)
   ended 195 units smaller. [Tower losses](CLASSIC_TOWER_LOSSES.md)
   included soldiers on ordinary land attacks. Test the
   original first and check military strength,
   advance delay and home protection separately.
2. **The narrower tower rule.** [Breaker](CLASSIC_TOWER_COVER.md)
   saved citizens even after removing any one map. The positive
   economic mean changes sign without 1549 P1 at one draw. The
   survivors included 215 fewer troops. Test it on the next eight
   maps with unchanged targets.
3. **Horsemen.** Removing 1202 leaves only +416 of the +11,019
   average. The median map also lost nine more citizens. Keep
   track of the unit actually replaced, particularly the Maceman.
4. **Wall repairs and surveying.** Dropping 1237 P1 at zero
   flips wall repairs from −247 to +364. Dropping 1238 as a
   map leaves a survey gain of just +14. Check direct staffing
   and the workers exposed after a breach.

The [retests](CLASSIC_ROLL_DEVELOPMENT.md#reopen-decisions-sensitive-to-a-single-match)
use new comparisons for these strategies. The old observations
remain in the record.

## How to read the checks

Require a matched roll table with at least eight maps and at
least two offsets including zero. Use all such tables in the
published roll series. Retain the larger four-draw comparison
where the mining pilot repeated the same games, including
the earlier shared cutoff on 1545. For the two opening
interventions the Copper clock moved after an earlier change
in Stone. Pair those by offset count, as in the
[launch study](CLASSIC_DOCK_TIMING.md). In the hospital table
the order time measures the effect of a different draw within
a policy. Leave its active median blank.

The [full table](results/classic_roll_influence.csv) reports
13 measures. Each map has equal weight, each seat within a
map has equal weight and all offsets in a seat count equally.
To remove a pair, recompute that seat's average on the
remaining offsets at the original cutoff. To remove a map,
omit every offset and seat on it. In the `neutral` check,
replace one difference with zero and leave all weights
unchanged. A tie never counts as a reversal. Keeping weights
fixed this way gives the same two negative economic reversals
and adds the unrestricted replacement rule to the six citizen
reversals. An especially bad result can be a real failure
on that opening. Keep it and replay it before changing the rule.

## Reproduction

```bash
p=tools/classic_ai/pilots/recovery
work=$(mktemp -d)
python3 -I "$p/copper_influence.py" "$work/influence" --archive docs/Ai/results
cmp "$work/influence/influence.csv" docs/Ai/results/classic_roll_influence.csv
cmp "$work/influence/screens.csv" docs/Ai/results/classic_roll_influence_sources.csv
```
