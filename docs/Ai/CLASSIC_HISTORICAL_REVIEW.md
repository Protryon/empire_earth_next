# Which older Classic trials deserve another run?

**The home guard's pursuit limit is worth testing again.**
Among 40 trials with a lower average lead after charging
for unit losses, only three improved that lead on the
median map. Each was sensitive to one game. One tested
a bundle already in the game. Another included a gold
placement rule that reduced total deliveries in every
town where the rule changed play.

## How many conclusions can one game reverse?

The [older scores](results/classic_roll_old_influence.csv)
include 1,877 pairs across 123 comparisons in 118 source
files. The same controls, maps and rules can appear in
several comparisons. The table counts comparisons,
including trials that were later adopted. A reversal
means that dropping one matched pair changes the sign
of the overall mean. Reaching zero is a tie.

| Measure | Better averages | Of those, reversed | Worse averages | Of those, reversed | Average tied | Median map tied |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Lead from deliveries and unit losses | 75 | 25 | 40 | 15 | 8 | 75 |
| Own citizen deaths in combat | 72 | 24 | 43 | 28 | 8 | 86 |
| Military exchange | 55 | 17 | 60 | 22 | 8 | 73 |
| Workers left | 76 | 33 | 39 | 19 | 8 | 83 |
| Army left | 57 | 25 | 58 | 23 | 8 | 80 |

Removing one pair can reverse 28 of 43 increases in
citizen deaths. In only four of the 43 did the median
map save citizens. A zero median can mean the rule
never took effect in many games. Check actual orders and
[conditions when workers died](CLASSIC_FOOD_LOSSES.md)
before inferring that a typical worker was safe.

## The three negative averages with a positive median

| Comparison | Mean lead change | Median map | Most influential loss | Mean without that map |
| --- | ---: | ---: | ---: | ---: |
| [Limit pursuits](CLASSIC_GUARD_RANGE.md#unselected-starts) | −589 | +533 | 919 | +1,988 |
| [Gold placement and repairs](CLASSIC_REPAIRS_AND_STORAGE.md#did-fixing-the-gold-site-help-the-town) | −6,426 | +351 | 657 | +964 |
| [Shipped changes since game three](CLASSIC_SINCE_GAME3.md) | −1,682 | +1,627 | 517 | +3,273 |

On 913–928, `rimkeep` saved 67 citizens and improved
the military exchange by 6,365 but finished with 81
fewer workers and 90 fewer soldiers. The later change
that lets guards see the whole post has shipped. Repeat
the pursuit check with that coverage in place.

The gold rule alone gave −6,257 on average. All six
affected towns made fewer deliveries. On 657 the loss
recurred with the repair check both enabled and disabled.
Adding the gold rule on top of the repair rule was
−10,402. Keep the narrower question about repair help
separate. The label `backupgrain` in the third row refers
to an entire Classic version in the comparison with game
three. It cannot isolate a change to granary placement.

The [first step home](CLASSIC_RAID_EXITS.md) got a second
look for a different reason. Two sets had favorable means
and zero median gain. The [second](CLASSIC_HOME_HOSPITALS.md)
ended with a smaller army. Count actual returns and
subsequent losses in the [new trials](CLASSIC_ROLL_DEVELOPMENT.md#test-pursuit-and-the-first-raid-step-with-current-guards).

## Scope and reproduction

Take `classic_*.csv` from the snapshot below, excluding
`classic_roll_*`, which has its [own review](CLASSIC_ROLL_INFLUENCE.md).
Require a control, at least eight maps, seed, seat, both
sample times and all seven metrics in
[the reader](../../tools/classic_ai/pilots/recovery/copper_history.py).
The [inventory](results/classic_roll_old_screens.csv)
sets aside 26 unequal rosters, 11 with multiple windows
on a seat and one with unequal numbers of seats per map.
Do not pair different start or end samples. Treat the same
label in two tables separately, since the engine, opponent
or baseline may have changed.

Average the paired changes within each map and then give
each map equal weight. Dropping a pair in a two-seat test
leaves the other seat representing that map. Dropping a
pair in a one-seat test drops the map. Keep the full
estimates, omission ranges and the corresponding map
and seat. The omission exercise measures sensitivity.
It does not justify removing any of the original games.

Run from the repository root in Bash. The final check uses
Lua 5.4 and exercises the two new overlays without changing
the installed scripts.

```bash
p=$PWD/tools/classic_ai/pilots/recovery
work=$(mktemp -d)
git archive 4ab692c367 docs/Ai/results | tar -xf - -C "$work"
python3 -I "$p/copper_history.py" "$work/docs/Ai/results" "$work/history"
cmp "$work/history/screens.csv" docs/Ai/results/classic_roll_old_screens.csv
cmp "$work/history/influence.csv" docs/Ai/results/classic_roll_old_influence.csv
python3 -I "$p/copper_history_tests.py"
for rule in roll-boundary raidlate; do
    dest=$work/$rule
    mkdir -p "$dest/classic_lua/lib"
    git show 7284b8dc55:data/ai/lib/groups.lua > "$dest/classic_lua/lib/groups.lua"
    (cd "$dest" && git apply --no-index --whitespace=error "$p/$rule.patch")
done
lua "$p/boundary_tests.lua" "$work"/{roll-boundary,raidlate}/classic_lua/lib/groups.lua
```
