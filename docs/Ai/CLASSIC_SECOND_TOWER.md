# A second tower for withdrawing citizens

A town may have two usable guard towers. Classic looked at the one nearest
the citizen under attack. When fighting surrounded that tower, the
workers could receive a long move toward the center of town or a distant
drop site. We tried the other towers before accepting that move.

## Finding the raids

We took [both Classic seats](results/classic_pressure_selections.csv) on 32
maps played from Prehistoric. For each player take the first minute
with the largest number of land citizens killed in combat from Copper
onward. Include the endpoints. Select the seat if at least eight
people died in that minute and the last order for at least half of
them was a militia withdrawal. This gives 15 raids on 14 maps.
The first six were used to choose the change. We kept 647 and all
eight cases from 649–664 separate for the next check. These are
deliberately difficult cases. For the fresh openings we include
every assigned seat.

The [first six replays](results/classic_pressure_surge_routes.csv) recorded
258 orders covering 3,230 worker selections. A worker can appear
many times. Of those selections, 2,315 were already in estimated
attack range, 228 had a direct line crossing that range, 23 ended
inside it and 664 were clear. The estimate allows a tile for
footprints with at least two tiles for melee. It describes a straight
line, without assuming the exact route a unit took.

In 220 deaths the last order before first contact was a militia
withdrawal. Already 199 of those 220 were in range at the order,
and only nine had a crossing from outside. For 132 the requested
direction was sideways or toward the raiders' average position.
For 103 the **whole group's** direction had that problem.
In [nine further replays](results/classic_pressure_recheck_routes.csv),
the corresponding counts were 192, 161, eight, 77 and 60.
This suggested testing a change of destination with the same workers.

## Two rules for choosing a tower

Both rules start in Copper and exclude Deathmatch. They apply to
an existing militia withdrawal with a tower in the search, a valid
destination, at least one worker and at most 64 raiders. The search
takes built, living, armed towers in distance order within 30 tiles
of the hit. A candidate must lie away from the mean raider position
as measured from the mean worker position. Check at most six such
candidates. Reject an isolated tower more than 24 tiles from home,
a tower within three tiles of the hit or eight of an attacker,
a destination in recent danger or near a visible armed enemy,
an unreachable tile or a route exposed to a known hostile tower.
The reach and hostile tower checks start at the victim.

* `secondpost` keeps the original destination if it already points
  away from the raiders and can be reached on land.
* `closepost` keeps a chosen first tower but also tries to replace
  a usable town or drop site. This can change the first choice much
  earlier in a siege.

For each seat, the neutral observer continued the verified save with
matching ticks. We checked both players' modules, the **first changed
command**, its accepted selection and the worker IDs. A redirected move
can precede the first changed simulation tick by a long time. On 634
the broader rule first changed an order at 5,991,671 ms. The first
different tick was at 6,170,081 ms.

## Results on the same starts

Values sum the indicated seats through the earlier common sample
of each pair. The peak column adds each seat's worst minute of
citizen losses. Net compares deposits less unit replacement costs
with the opponent. The early loss on 658 changes the shared cutoff
and therefore the control totals for the two second sets.

| Cases | Rule | Land lost | Peak | Boats lost | Soldiers lost | Buildings lost | Workers left | Army left | Their army | Deposits | Net |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [First six](results/classic_pressure_surge.csv) | Original | 371 | 112 | 24 | 177 | 161 | 462 | 90 | 359 | 49,171 | −104,044 |
| First six | secondpost | 260 | 92 | 33 | 181 | 156 | 514 | 107 | 358 | 49,584 | −96,412 |
| First six | closepost | 266 | 81 | 16 | 160 | 130 | 568 | 173 | 359 | 53,537 | −88,216 |
| [Next nine](results/classic_pressure_recheck.csv) | Original for secondpost | 434 | 148 | 32 | 327 | 147 | 867 | 181 | 641 | 95,989 | −106,814 |
| Next nine | secondpost | 356 | 109 | 31 | 290 | 159 | 910 | 176 | 620 | 97,845 | −98,226 |
| Next nine | Original for closepost | 432 | 148 | 32 | 326 | 130 | 869 | 182 | 620 | 95,974 | −95,314 |
| Next nine | closepost | 375 | 120 | 27 | 264 | 161 | 900 | 184 | 640 | 98,755 | −86,807 |

The narrower rule reduced land losses in each of the first six cases
and in four of the next nine. One case got worse by one and four tied.
The broader rule had four increases in the second set. On 657 P2
it lost 13 extra workers. On 658 the town fell about seven minutes
earlier than with the narrow rule. We carried `secondpost` forward.

### Following the same citizens

Take the first redirected crew in each trial and follow its members
for five minutes. For the alternate order, verify that the workers
are identical and in the same order. A new job is an accepted gather,
build, wall or repair order. Count a delivery only when a positive
amount arrives. A worker can deliver and die within the window.

| Cases and rule | Workers | Lost in one minute | Lost in five | New job | Job by one minute | Delivered | Amount | Alive without delivery |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [First six](results/classic_pressure_surge_crews.csv), original | 98 | 33 | 65 | 64 | 57 | 18 | 289 | 19 |
| First six, secondpost | 98 | 13 | 32 | 85 | 81 | 32 | 548 | 36 |
| [Next nine](results/classic_pressure_recheck_crews.csv), original | 128 | 41 | 62 | 81 | 36 | 26 | 488 | 40 |
| Next nine, secondpost | 128 | 25 | 49 | 102 | 26 | 21 | 315 | 60 |

Six of the nine later replays had a redirection under the narrow
rule. In those six all 60 survivors without a delivery received a
gather order and also at least one further withdrawal. On 647 alone
there were 39 such survivors. A separate check below looks at the
order of events. The broader rule first affected different crews.
Five-minute losses in those groups fell from 46 to 39 of 73 on the
first six and from 53 to 44 of 97 on the next nine.

### An earlier field alarm

On [635 and 643](results/classic_pressure_bell.csv) we also tried withdrawing
up to eight gatherers near a group of at least three approaching
soldiers who outnumber local defenders. The check requires a safe
tower, a quiet interval since the last alert and an enemy leader
within 24 tiles of town. `firstbell` checks five tiles or two beyond
the leader's range. `bellreach` extends this to seven or three beyond
range. The comparison here is with `secondpost`. The first alarm
reduced land losses from 124 to 119 but buildings lost rose from 61
to 89. The wider alarm lost 152 land workers and 86 buildings. We
did not promote either rule.


## Why do some survivors still deliver nothing?

The automatic danger recall is separate from the militia response.
Every AI step it checks the current positions of the workers on the
resource lists. If one of them is inside a warning radius, Classic
moves that worker to town and makes them available for reassignment.
A new gather order can therefore be followed at once by another
withdrawal. The [original recall study](CLASSIC_RECALLS.md)
verified worker positions for this failure on earlier scripts.

We compared each move's requested destination with all recorded
warning circles on that seat in the preceding 30 seconds, including
the endpoints. A warning can have a four- or eight-tile recall
radius. The ten-tile exclusion for new jobs is a different check.
This reconstructs recent exposure at the destination. A warning
still in memory pending the next cleanup may be older. An attack
elsewhere can trigger a move into a different warning.

Count one selection per worker per accepted danger recall. A quick
recall immediately follows an accepted gather order in that worker's
history, at most three seconds later, with no positive deposit
between or at the two timestamps. A repeated cycle consists of
a danger recall, a gather order and a danger recall with no deposit
from the gather order through the second move. It has no three-second
limit. These sets overlap.

| Games | Selections | Inside | Quick | Quick inside | Repeated | Repeated inside |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [633–648](results/classic_pressure_protect_cycles.csv), both players | 6,349 | 1,319 | 2,246 | 1,034 | 1,684 | 631 |
| [649–664](results/classic_pressure_metals_cycles.csv), both players | 6,740 | 981 | 2,076 | 808 | 1,643 | 455 |
| [15 replay windows](results/classic_pressure_secondpost_cycles.csv), secondpost | 2,067 | 863 | 798 | 587 | 860 | 536 |

These counts are concentrated. In the full games 643 P2 and 658 P1
account for 828 of the 1,842 quick selections that targeted a warning
circle. In the replays 643 P2 alone accounts for 488 of the 536
repeated cycles ending inside. These are useful cases for diagnosing
why the orders recur. A result on that one map needs to travel to
other maps before it should affect general play.

## New openings 665–680

Each of 16 Prehistoric starts ran four times, with a limit of 150 game
minutes. Even seeds tested P1 and odd seeds P2. Each line compares
the same seat up to the earlier sample on each map. The terminal
result covers the whole match. The only change in results was 680 P1,
from a time limit to a win in all three alternatives. There were two
other wins and no losses. The five comparisons share the same 64 games.

| Change | Bronze / Dark / Middle | Land lost | Boats lost | Soldiers lost | Buildings lost | Deposits | Net |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Second tower](results/classic_pressure_post.csv) | 16/14/11 → 16/14/10 | 790 → 902 | 166 → 167 | 2,892 → 2,930 | 597 → 591 | 1,643,446 → 1,618,986 | +72,150 → +100,340 |
| [Repair rule](results/classic_pressure_helper.csv) | 16/14/11 → 16/14/12 | 791 → 923 | 166 → 126 | 2,892 → 2,795 | 597 → 649 | 1,645,978 → 1,627,251 | +75,150 → +129,378 |
| [Both](results/classic_pressure_combined.csv) | 16/14/11 → 15/13/11 | 779 → 869 | 166 → 141 | 2,872 → 2,781 | 597 → 676 | 1,630,682 → 1,575,662 | +60,931 → +72,267 |
| [Add the tower to the repair rule](results/classic_pressure_bothpost.csv) | 16/14/12 → 15/13/11 | 911 → 869 | 126 → 141 | 2,795 → 2,781 | 649 → 676 | 1,611,748 → 1,575,662 | +114,498 → +72,267 |
| [Add the repair rule to the tower](results/classic_pressure_bothhelp.csv) | 16/14/10 → 15/13/11 | 891 → 869 | 167 → 141 | 2,912 → 2,781 | 591 → 676 | 1,608,223 → 1,575,662 | +89,893 → +72,267 |

Net is both players' income less replacement costs, subtracted in
the tested seat's favor. A player with falling production can gain
on an opponent whose production falls faster. Keep the individual
totals. With the tower the tested army went from 883 to 1,146 against
693 to 732, but the workforce fell from 2,321 to 2,230. With the
repair rule the army rose from 887 to 1,064 against 687 to 574,
while workers fell from 2,320 to 2,170. Spending records for the
[tower](results/classic_pressure_post_spend.csv), [repair rule](results/classic_pressure_helper_spend.csv),
[both](results/classic_pressure_combined_spend.csv),
[additional tower](results/classic_pressure_bothpost_spend.csv) and
[additional repair rule](results/classic_pressure_bothhelp_spend.csv) use
the corresponding cutoffs.

### When do the losses start?

Follow each side from the first changed order. Exclude events in
that millisecond and keep only complete intervals. Count all land
citizens killed by the opponent in each interval. The second number
in the last column counts buildings lost with the opponent credited.
Each horizon starts at the same order. Longer windows can have
fewer games.

| Change | 1 minute | 5 minutes | 15 minutes | Games at 15 minutes and buildings lost |
| --- | ---: | ---: | ---: | ---: |
| [Second tower](results/classic_pressure_post_near.csv) | 15 → 14 | 23 → 31 | 43 → 60 | 10, 44 → 51 |
| [Repair rule](results/classic_pressure_helper_near.csv) | 2 → 0 | 20 → 13 | 40 → 33 | 12, 62 → 73 |
| [Add the tower](results/classic_pressure_bothpost_near.csv) | 18 → 15 | 45 → 51 | 32 → 52 | 7, 49 → 46 |
| [Add the repair rule](results/classic_pressure_bothhelp_near.csv) | 1 → 0 | 19 → 14 | 39 → 30 | 12, 39 → 66 |

The tower redirected 58 groups on ten maps. Of the [49 workers in
the first groups](results/classic_pressure_post_crews.csv), 12 died on each
side within the next five minutes. More made at least one delivery
(17 → 23), with almost identical amounts (365 → 364). [With the
repair rule](results/classic_pressure_bothpost_crews.csv), the first groups
lost 15 → 11 of 82 and delivered 627 → 842. The same gains do
not extend to the rest of town.

The [repair crew records](results/classic_pressure_helper_sites.csv) show
173 → 108 repairs at recently hit sites. Deaths following those
jobs fell from 29 to 14. In the complete games, combat deaths on
land rose from 472 to 606. On **672 alone** the increase was 158.
Deaths following gather orders on that map rose by 122. Another
25 of the increase followed repair orders. The change in deaths
including boats rose from +29 to +143 in the final ten minutes.

On 672 the first change came at 4,374,296 ms. Worker 16777774
originally went to Settlement 16777292 under spearman fire. In
the trial that worker went to 16777401 and delivered 14 there
about 25 seconds later. The attacked building fell after 34.314
and 33.744 seconds respectively. The point of skipping the first
repair was reasonable. Those final losses happened more than an
hour later. A new sample is worth more than treating this single
finish as a verdict. Also track the buildings lost early when
[withholding helpers under the tower rule](results/classic_pressure_bothhelp_sites.csv).

### Repeat difficult stretches

[Seven shorter replays](results/classic_pressure_revisit.csv) start before
decisions on the affected maps. Compare each rule against its own
control for the listed seats. These maps were picked after seeing
the outcomes. The tower rule (670, 672, 675, 676, 679) saved 25
buildings and cost 50 extra land citizens. Two of three Bronze
advances fell outside the window. Deposits fell by 10,049 and
armies finished at 90 against 403, down from 145 against 329.
The repair rule (668, 672, 675, 677, 679) saved 17 buildings
with four extra land losses and deposits within 72 of control.
The narrower storage exception (`standstore`) brought land losses
on 672 and 675 from 32 to 22, with the remaining army falling
from 67 to 22. Keep these experiments separate.

## Where automatic recalls end

The automatic 30-second recall is separate from the initial militia
move. Starting from `secondpost`, `drytower` changes this recall only
when a warning circle contains the destination in town. Try up to six
living, built, armed towers within 24 tiles of town in query order.
Require no current warning, no visible armed enemy within eight,
land reachability from town and no known hostile tower on that leg.
We still lack proof of a clear route for each worker. `drydrop` also
tries a drop site. `nearzone` widens the trigger to ten tiles.

| Cases | Land lost | Boats lost | Peak | Soldiers lost | Buildings lost | Deposits | Quick recalls | Repeated recalls |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [First four](results/classic_pressure_drycheck.csv), [cycles](results/classic_pressure_drycheck_cycles.csv) | 208 → 195 | 24 → 32 | 68 → 67 | 95 → 83 | 122 → 105 | 19,538 → 20,080 | 604 → 313 | 672 → 517 |
| [Next six](results/classic_pressure_dryhold.csv), [cycles](results/classic_pressure_dryhold_cycles.csv) | 311 → 283 | 30 → 31 | 82 → 66 | 195 → 184 | 114 → 112 | 41,515 → 44,407 | 152 → 178 | 132 → 229 |
| [Later five](results/classic_pressure_drylater.csv), [cycles](results/classic_pressure_drylater_cycles.csv) | 171 → 163 | 26 → 10 | 51 → 45 | 337 → 340 | 85 → 102 | 116,654 → 119,903 | 51 → 75 | 107 → 122 |

On 653 the change saved 33 citizens. On 655 it cost 13. On 658
the game ended sooner, about minute 139 instead of 147. Only 672
changed among the last five replays. The wider rule on the first
four cut quick recalls to 114 and repeats to 107, yet lost 213 land
citizens. The drop fallback cost 323 in the second set. Fewer
repeated orders alone are a poor target. Test the tower destination
independently of `secondpost` before considering it for general play.

## Automatic recalls on their own

The full comparison above changed the initial militia withdrawal.
Remove that change. Keep just the fallback to an existing tower
when town itself is inside the recall circle. `drysolo` uses the
same checks as `drytower`. On the same 15 windows it cost three
more fishing boats and saved 78 land citizens.

| Replays | Land lost | Boats | Peak | Soldiers lost | Buildings lost | Deposits | Net |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [First four](results/classic_pressure_alonefirst.csv) | 301 → 294 | 15 → 20 | 82 → 83 | 85 → 78 | 131 → 140 | 18,642 → 18,425 | −89,057 → −86,156 |
| [Next six](results/classic_pressure_alonemore.csv) | 388 → 325 | 31 → 29 | 121 → 82 | 231 → 240 | 99 → 118 | 39,659 → 42,592 | −109,489 → −103,608 |
| [Later five](results/classic_pressure_alonelater.csv) | 121 → 113 | 17 → 17 | 31 → 31 | 316 → 306 | 110 → 104 | 126,703 → 127,582 | −92,828 → −90,274 |

Quick recalls fell in the [first set](results/classic_pressure_alonefirst_cycles.csv)
from 543 to 136. In the [second](results/classic_pressure_alonemore_cycles.csv)
they were 124 → 123 and in the [third](results/classic_pressure_alonelater_cycles.csv)
40 → 31. The largest improvement in citizen losses came from the
second set. Count both deaths and time away from work.

## Fresh maps 681–696

Run the controls and each independent change from Prehistoric through
150 game minutes. The tested player is P1 on even seeds and P2 on
odd seeds. Each row uses the earlier cutoff for that particular pair.

| Rule | Wins / losses / caps | Bronze / Dark / Middle | Land lost | Boats | Soldiers lost | Buildings lost | Deposits | Net |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Automatic recall](results/classic_pressure_automatic.csv) | 2/2/12 → 2/2/12 | 14/14/12 → 14/14/11 | 1,075 → 1,091 | 217 → 211 | 2,859 → 2,848 | 757 → 747 | 1,575,220 → 1,570,242 | +162,995 → +166,266 |
| [Repair rule](results/classic_pressure_crewland.csv) | 2/2/12 → 3/2/11 | 14/14/12 → 13/12/12 | 1,075 → 1,227 | 217 → 279 | 2,853 → 2,783 | 756 → 815 | 1,568,609 → 1,523,064 | +156,718 → +91,131 |

Only four maps changed with the automatic recall. It saved 21 land
citizens on 692. It cost 34 on 693, where the AI missed Middle.
The other two first changed after minute 144. Keep this idea for
raids on home and leave the existing automatic destination in place
for now. See [resource use](results/classic_pressure_automatic_spend.csv).

With the repair rule, [recently hit sites](results/classic_pressure_crewland_sites.csv)
received 461 → 245 offers. Combat deaths following those repairs fell
from 112 to 43. Combat deaths following gathering rose from 447
to 620. In the [five minutes following the first change](results/classic_pressure_crewland_near.csv)
combat deaths across the 11 changed seats were 24 → 12, and
enemy destruction of buildings 6 → 8. Over 15 minutes on the ten
seats with enough time, the corresponding numbers were 47 → 21 and
37 → 36. The [spending](results/classic_pressure_crewland_spend.csv) details
show what each side could still afford to order.

681 became a win. On 686 Bronze moved from minute 93.16 to
112.66. On 693 it moved from 83.35 to beyond 150. Together 686
and 693 added 230 land deaths. Both were still in Copper when the
first order changed. The repair rule reduced deaths after work at recently hit sites in
all three banks. Withholding the repair can also leave the site
open to further damage as the enemy arrives. Treat those as separate
outcomes. A useful next comparison is to withhold help only once
the army can fight away from home.

Across 649–696, split by the control's first Bronze time at the
changed decision. 27 first changed before Bronze, 11 after, ten
never changed. The earlier decisions went with +302 land deaths,
−106 soldier losses and −37,099 deposits. The later ones went
with −63 land deaths, −245 soldier losses and +775 deposits.
This split was chosen after the runs. It cannot predict the outcome
of waiting until Bronze on the first 27 maps.

## Reproduction

Use the [duel and window functions](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [set_base, play_window and score_pair](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction).
The two earlier banks are `protected` and `metals` from the latter page.
Use the current reporting tools, overlay recipes and a release build
of the simulator at the stated revision. Only the tested seat receives
the overlay. Check the other seat against the original modules.

```bash
python3 -I "$p/refuge_samples.py" "$protected"/selfplan/[0-9]*[0-9] "$metals"/selfplan/[0-9]*[0-9]
for bank in "$protected" "$metals"; do
    python3 -I "$p/recall_cycles.py" "$bank"/selfplan/[0-9]*[0-9]
done

# Set exe to the f10cf52b72 simulator.
set_base d75ce8945f
games=()
trials=()
check_towers() {
    local group=$1 n=$2 s=$3 start=$4 stop=$5
    local folder=$work/$group
    shift 5
    play_window "$group" "$n" "$s" "$start" "$stop" surgewatch secondpost closepost "$@"
    for t in secondpost closepost; do
        trials+=(--window "$folder/surgewatch/$n" "$folder/$t/$n")
    done
}
check_towers surge 634 2 95 114 postwatch
check_towers surge 635 1 138 150 postwatch
check_towers surge 636 1 101 119 postwatch
check_towers surge 639 1 133 150 postwatch
check_towers surge 642 1 74 92 postwatch
check_towers surge 643 2 116 134 postwatch
read_windows() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"
    python3 -I "$p/refuge_orders.py" "${trials[@]}"
    python3 -I "$p/refuge_samples.py" --routes "$@"
}
read_windows "$work"/surge/surgewatch/[0-9]*[0-9]
games=()
trials=()
check_towers recheck 647 2 105 124

# Set exe to the d4fec742cd simulator.
set_base f6357610ca
check_towers recheck 649 1 73 92
check_towers recheck 653 2 129 148
check_towers recheck 655 2 141 150
check_towers recheck 657 1 108 127
check_towers recheck 658 1 129 148
check_towers recheck 659 2 125 144
check_towers recheck 660 2 62 81
# Retain both independent source saves for the two seats on 657.
primary=$work
work=$primary/other
mkdir -p "$work"
ln -s "$primary/scripts" "$work/scripts"
check_towers stonefall 657 2 86 105
work=$primary
read_windows "$work"/{recheck,other/stonefall}/surgewatch/[0-9]*[0-9]
python3 -I "$p/recall_cycles.py" --trials "$work"/{surge,recheck,other/stonefall}/secondpost/[0-9]*[0-9]
```

For the alarm use the same `surge` saves for 635 and 643 with the
original simulator and base. Use `window_pressure` directly with
`bellwatch`, `firstbell`, `bellreach`. Compare `bellwatch` ticks to
`secondpost`. Include the earlier `secondpost` trials in the score table.
For controls with several outputs on the same seat, use the matching
label, seat and common end in the score table.

For the 16 new openings, set `exe` to the `414ed5236a` simulator.

```bash
set_base f6357610ca
seeds=({665..680})
bank=$work/lookoutall
for seed in "${seeds[@]}"; do
    for tag in selfplan secondpost shorecover refugepair; do
        play_pressure "$bank" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pair "$bank" selfplan secondpost post --module militia.lua
score_pair "$bank" selfplan shorecover helper --module civ.lua
score_pair "$bank" secondpost refugepair bothhelp --module civ.lua
score_pair "$bank" shorecover refugepair bothpost --module militia.lua
score_pair "$bank" selfplan refugepair combined --module militia.lua --module civ.lua
python3 -I "$p/refuge_orders.py" --games "$work/post.csv" "$bank/selfplan" "$bank/secondpost"
python3 -I "$p/refuge_orders.py" --games "$work/bothpost.csv" "$bank/shorecover" "$bank/refugepair"
```
### Matching the shorter intervals

Save each output of `refuge_orders.py --games` as
`$work/post_crews.csv` and `$work/bothpost_crews.csv` respectively.
Use the check itself to find the first accepted change. A command
that did not alter the next sampled tick may still have reached the
same selected citizens.

```bash
decision_windows() {
    local label=$1 audit=$2 old=$3 new=$4
    python3 -I "$p/decision_windows.py" "$work/$label.csv" "$work/${label}_$audit.csv" \
        "$bank/$old" "$bank/$new" >"$work/${label}_near.csv"
}
decision_windows post crews selfplan secondpost
decision_windows bothpost crews shorecover refugepair
decision_windows helper sites selfplan shorecover
decision_windows bothhelp sites secondpost refugepair

games=()
play_window revisit 668 1 69 100 coverwatch shorecover
play_window revisit 670 1 104 136 surgewatch secondpost drytower
play_window revisit 672 1 56 103 surgewatch coverwatch shorecover secondpost refugepair standstore drytower
play_window revisit 675 2 71 104 surgewatch coverwatch shorecover secondpost refugepair standstore drytower
play_window revisit 676 1 96 127 surgewatch secondpost drytower
play_window revisit 677 2 69 100 coverwatch shorecover
play_window revisit 679 2 86 117 surgewatch secondpost coverwatch shorecover drytower
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${games[@]}"
```

For the earlier recall cases reuse the verified saves and simulators
in the tower table above. On 634, 635, 639 and 643 rerun
`window_pressure` with each of `drytower`, `drydrop`, `nearzone`
and `drywatch`. Compare `drywatch` ticks directly to the matching
`secondpost` run. On 647, 653, 655, 657 P1, 658 and 659 repeat for
`drytower` and `drydrop`. For 647 select the earlier simulator and
base. Use a separate cutoff for each pair.

```bash
recalls() {
    local label=$1 folder=$2
    shift 2
    python3 -I "$p/window_pairs.py" --base "$work/$folder/secondpost" --module militia.lua \
        --cycles "$work/${label}_cycles.csv" "$@" >"$work/$label.csv"
}
recalls drycheck surge "$work"/surge/{drytower,drydrop,nearzone}/{634,635,639,643}
recalls dryhold recheck "$work"/recheck/{drytower,drydrop}/{647,653,655,657,658,659}
recalls drylater revisit "$work"/revisit/drytower/{670,672,675,676,679}
```

For the independent `drysolo` comparisons run `play_window` on
the same fifteen saves used for `drytower`, under the same simulator
and AI base in each case. Run the `recalls` function with
`--base "$work/$folder/surgewatch"` and `drysolo` as the only
alternative. All `surgewatch` traces must match the original
continuations. For the 16 new starts use the `ff7724b1a5` executable.

```bash
set_base f6357610ca
seeds=({681..696})
bank=$work/crewtest
for seed in "${seeds[@]}"; do
    for tag in selfplan shorecover drysolo; do
        play_pressure "$bank" "$tag" "$seed" "$((1+seed%2))" 9000
    done
done
score_pair "$bank" selfplan shorecover crewland --module civ.lua
score_pair "$bank" selfplan drysolo automatic --module militia.lua
decision_windows crewland sites selfplan shorecover
```
