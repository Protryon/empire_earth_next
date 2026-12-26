# Can Classic finish the fields it is counting?

Classic was counting four unfinished fields anywhere in its territory
as the next four food jobs. The [builders](../../data/ai/classic_lua/resource.lua)
skip a field if an enemy is nearby or the area was hit recently.
A raided granary could therefore hold up another one across town.
The workers did exactly what the safety rule told them to do.

The [food planner](../../data/ai/classic_lua/econ.lua) now uses the same
search as its builders. Stop after finding **four usable foundations**.
Keep looking past the first four IDs when necessary. Fields still in
danger remain off limits. A site can become available again when the
danger clears.

Only the extra granary request uses this test. From Copper on, the
stock must fall short of planned food expenditure and the town must
have at least ten gatherers left over after filling its target jobs.
They may be working elsewhere. A safe empty field, other available
food capacity, a queued granary or one under construction takes
priority. Towns relying on fishing skip this request.

## Where the delay came from

Testing a lone soldier's response to siege revealed a food shortage
on map 1956. In that fight Classic had 32 staffed fields, no vacant
finished fields and **seven unsafe foundations**. The old check
repeatedly reported `granary=unfinished`. At 5,515,208 ms the revised
check requested a granary with 19 spare gatherers. It paid at
5,516,234 ms. The next granary in the original game cost wood at
6,261,110 ms, 12m25s later.

The [short replays](results/classic_farm_capacity_replay.csv) start
from the same save requested at 5,482,766 ms. Keep the experimental
`soloPost` defense in all three cases. Take zero, one, five or ten
extra random draws on the decision at 5,497,766 ms. Each of the four
control replays matched 1,070 simulation ticks and the recorded
events of its full game. Count the next 15 minutes from that decision.
These are four variations of one battle.

| Rule | Paid sites | Wood paid | Received food | Food at new sites | All food | All deliveries | Citizen deaths |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Count every foundation | 8 | 848 | 4 | 1,440 | 27,212 | 50,536 | 136 |
| Count safe ones | 28 | 2,968 | 11 | 4,458 | 32,885 | 56,015 | 92 |
| Count safe ones, space out the extra orders | 19 | 2,014 | 8 | 4,698 | 33,622 | 57,807 | 76 |

The third rule waits three minutes after the previous extra request
when counting unsafe fields would have blocked another request.
The ordinary wait is one minute. A building paid near the end has
little time to see a delivery. The first delivery to a new granary
can also come from an older field.

## Earlier games with blocked farms

Of 53 earlier controls we took the seven longest runs of reported
`granary=unfinished` decisions and the map above. Consecutive
reports could be at most 65 seconds apart. Use the ordinary army
in both seats and play again from Prehistoric. On these eight
[deliberately selected games](results/classic_farm_capacity_selected_games.csv)
the safe count increased deliveries seven times. The average gain
was 14,539 and the median was 14,919. The military exchange improved
by 1,884 on average and fell by 645 at the median. One loss ran to
the time limit instead.

[Thirty minutes after the first new request](results/classic_farm_capacity_selected_windows.csv),
food delivery rose by 16,081 and wood delivery fell by 9,404 across
the eight games. Classic spent an extra 3,889 wood on granaries.
It had 93 more workers, paid 4,780 less for troops and lost 33 more
citizens. On map 2417 it spent 3,795 less on soldiers, lost 6,345
less in military units and finished the half hour with 37 more
troops. Across all eight, the median army was 4.5 units smaller.
Keep spending, casualties and surviving forces separate.

## Fresh games from Prehistoric

**Count the safe foundations and keep the one-minute wait.** The
same fields are now usable in both decisions. On [16 new maps](results/classic_farm_capacity_screen.csv),
seven pairs had identical game logs and simulation ticks. The other
nine got their next granary sooner. We kept the original pair on
each map and ran three more comparisons with one, five and ten
extra random draws at the food decision. Both versions drew the
same numbers for the tested player. The clock starts at the first
new request even when payment takes several minutes. The opponent
runs the unmodified Classic in every game.

Each of the 36 pairs paid for its first new granary sooner with the
change. The median lead was 2m58s. In 30 pairs both versions saw
a deposit at a newly paid site in the first 15 minutes. That first
deposit came sooner in 24 of the 30, with a median lead of 2m09s.
One additional pair saw an early delivery only in the control and
one only in the trial. In four pairs neither version did.

| [First half hour](results/classic_farm_capacity_fresh_windows.csv) | Previous | Safe count | Median paired change |
| --- | ---: | ---: | ---: |
| Granaries paid for | 178 | 249 | +1.5 |
| Wood paid for those orders | 21,433 | 29,548 | +168.5 |
| New granaries receiving food | 138 | 184 | +1 |
| Food delivered to new granaries | 75,780 | 99,607 | +660 |
| All food | 314,462 | 329,587 | +340.5 |
| All resources | 791,976 | 795,240 | −98 |
| Gold | 107,919 | 101,099 | −150 |
| Military spending | 210,270 | 211,775 | −5 |
| Land workers alive | 4,637 | 4,797 | +6.5 |
| Army alive | 1,451 | 1,464 | 0 |
| Land worker losses, all causes | 612 | 702 | +0.5 |
| Completed buildings lost | 213 | 197 | 0 |

That is a costly start. The extra food at all sites together was
smaller than the gain at new granaries. Some deliveries moved between
drop sites. The higher payments for granaries also used wood that
could have gone to defenses. At 15 minutes total food was still down
941. By 30 minutes food had increased by 15,125, with less wood,
gold and stone delivered.

Across the [complete comparisons](results/classic_farm_capacity_fresh_games.csv)
Classic received **112,087 more resources**. The mean paired gain
was 3,114 and the median was 4,722. There were 22 gains and 14
declines. Average the four draws on each map first and eight of
nine maps gained deliveries, with a median gain of 3,221. The map
with the largest decline, 2775, ranged from −38,592 to +9,042.
Draws on the same map share an opening and are correlated.

* Wins rose from seven to eight, losses stayed at three and
  unfinished games fell from 26 to 25. This panel gives little
  evidence about the win rate.
* Each arm reached Bronze in 34 games and Dark in 26 by the common
  sample. Of 32 pairs reaching Bronze in both arms the median
  difference was 21 seconds later.
* Military exchange fell by 92 per pair on average. The median
  change was +90. Land worker deaths caused by the opponent rose
  from 3,381 to 3,698. Both versions had 592 such deaths
  before the request.

## What happened to the extra workers?

Map 2767 accounted for 223 of the 317 extra deaths across all
four sequences. The game records the job at the
first hit in the attack. A farmer who switched to fleeing or
fighting still counts as a farmer.

| Job at contact after the request | Previous | Safe count | Change |
| --- | ---: | ---: | ---: |
| Farming | 500 | 521 | +21 |
| Wood | 610 | 855 | +245 |
| Building | 310 | 507 | +197 |
| Iron | 326 | 267 | −59 |
| Gold | 274 | 287 | +13 |
| Other | 769 | 669 | −100 |

Deaths with ten or more nearby enemies went up by 420. Other
deaths fell by 103. The enemy count includes armed towers and
ships as well as soldiers. The numbers are consistent with larger
attacks reaching several jobs at once. They cannot tell us whether
a particular build order exposed a worker.

On 2775 in the original draw the safe count left 26 troops after
ten minutes against 11 in the control. But the opponent kept 19
raiders alive through three short raids and sent 25 on the next
push. By minute 12 the opponent was in Bronze and had 53 army units.
The town was still in Copper with 21. In one two-minute interval
Phalanxes killed 23 of the 24 citizens lost in combat. A separate
experiment checks what the idle barracks could buy while saving
for Bronze.

## Return to the game five map

The [High opening](results/classic_farm_capacity_high_games.csv)
has a different economy. The safe count advanced the first payment
by 92 seconds on each draw. In
[four matched half hours](results/classic_farm_capacity_high_windows.csv)
the first load reached a new granary within two seconds of the
original time in every game. Total deliveries fell by 3,520 and
on-map citizen losses rose from 146 to 211. Across the full games
deliveries increased by 13,546 in total and citizen combat deaths
fell by 68. But military exchange fell in all four, by 27,155 in
total. One unfinished game became a loss. This map remains a
defense test. These are Classic opponents on the original map,
with different decisions from the human game.

## Should Classic wait longer between granaries?

Keep the one-minute wait. Both policies counted only usable
foundations. The alternative waited three minutes after a request
if at least four fields were still unfinished and fewer than four
were safe. This could give the builders time to finish a granary
before the next one took more wood.

We reused the nine affected maps. Draw the same numbers in both
games at the first extra request under the one-minute rule. Include
the pair even if the longer wait first takes effect much later.
The unmodified opponent and openings stayed the same. We recomputed
the common stopping time for each pair, so the one-minute totals
can differ from the earlier comparison.

| [First 30 minutes, 36 pairs](results/classic_farm_capacity_wait_windows.csv) | One minute | Three minutes |
| --- | ---: | ---: |
| Granaries paid for | 249 | 229 |
| Wood spent on those orders | 29,548 | 27,333 |
| Food delivered to new granaries | 99,607 | 87,478 |
| Food delivered to all sites | 329,587 | 321,932 |
| Gold delivered | 101,099 | 104,952 |
| Military exchange | +4,505 | +13,350 |
| Completed buildings lost | 197 | 225 |
| Land workers alive | 4,797 | 4,628 |

The longer wait helped early gold and military exchange. Over the
[full comparisons](results/classic_farm_capacity_wait_games.csv)
it reduced total deliveries by 59,545, a mean loss of 1,654 and
a median loss of 98. There were 17 gains, 18 declines and one tie.
Average the draws within each map first and eight of nine maps
lost income, with a median loss of 2,132. Military exchange fell
by 913 on average and 620 at the median. Classic lost 108 fewer
workers in combat and killed 292 fewer enemy workers. Wins rose
from eight to nine and losses from three to four.

On the High opening, the longer wait cost only 225 in deliveries
across [four half hours](results/classic_farm_capacity_wait_high_windows.csv),
but completed building losses rose from 36 to 85. In the
[long comparisons](results/classic_farm_capacity_wait_high_games.csv)
military exchange improved in all four. Classic also lost 434
more workers in combat, delivered 72,604 less and lost two games
that previously reached the time limit. Military exchange alone
would give the wrong recommendation here.

## Reproduce the farm comparison

Use a separate checkout of `c0169caea9` as the working directory,
`report` for the checkout containing these tools, `sim` for the matching
[profile-guided simulator](CLASSIC_GUIDED_BUILDS.md) and `out` for a
new absolute directory. The executable used here has SHA-256 beginning
`ad6d5443232b`. For the earlier eight selected starts use
`3559de1051` with `c43b19697b56`, the seed and seat columns from the
selected table and only count zero. Keep the same executable and data
for both sides of each comparison.

The example runs the ordinary delay on 16 new maps. Use a fresh
directory and change `trial` to `spacedPlots` for the longer delay.
For the game five opening use just seed 336257649 in seat two.
Replace the random civilization flag with `--resources high
--opponent-civ "Kingdom of Israel" --local-player-limits`.
The optional reference log checks the opening and records the
human economy for comparison. It supplies no player decisions.

```bash
set -euo pipefail
export EE_AI_EXP=deposits,spending
p="$report/tools/classic_ai/pilots/recovery"
a="$out/arms"
banks=("$out/seat1" "$out/seat2")
trial=safePlots
flags=(--random-civ)
counts=(0 1 5 10)
mkdir -p "${banks[@]}" "$a"/rng{home,safePlots}00 "$a/rng${trial}00"
python3 -IB "$p/copper_roll.py" data/ai/classic_lua/main.lua "$a/rnghome00/main.lua" 0
cp "$a/rnghome00/main.lua" "$a/rng${trial}00/"
patch -s -F0 -o "$a/rngsafePlots00/econ.lua" data/ai/classic_lua/econ.lua <"$p/escort_trials/safePlots.patch"
if [[ "$trial" = spacedPlots ]]; then
    patch -s -F0 -o "$a/rngspacedPlots00/econ.lua" "$a/rngsafePlots00/econ.lua" <"$p/escort_trials/spacedPlots.patch"
fi
play_farm() {
    local seed=$1 seat=$2 tag=$3
    python3 -IB tools/classic_ai/local_duel.py "${banks[seat-1]}/$tag/$seed" \
        --seed "$seed" --seconds 9000 --exe "$sim" "${flags[@]}" \
        --candidate-seat "$seat" --candidate "$a/$tag"
}
echo seed,seat,offset >"$out/starts.csv"
for seed in {2760..2775}; do
    seat=$((1 + seed % 2))
    echo "$seed,$seat,0" >>"$out/starts.csv"
    for arm in home "$trial"; do play_farm "$seed" "$seat" "rng${arm}00"; done
done
python3 -IB "$p/copper_counterfire.py" "${banks[@]}" "$out/starts.csv" "$out/full.csv" \
    --baseline home --trial "$trial" --modules econ.lua --seconds 9000 --from-start
args=("$out/full.csv" "${banks[@]}" --counts "${counts[@]}")
python3 -IB "$p/farm_capacity.py" "${args[@]}" --prepare "$a" >"$out/decisions"
while read -r seed seat ms spare; do
    for n in "${counts[@]:1}"; do
        for arm in home "$trial"; do
            play_farm "$seed" "$seat" "rng${arm}At${ms}R${n}00"
        done
    done
done <"$out/decisions"
python3 -IB "$p/farm_capacity.py" "${args[@]}" --score "$out/$trial"
```

For the direct comparison, continue from the ordinary one-minute
run above. Reuse its games and decision times. Run the three-minute
policy on the same affected maps before preparing the extra draws.

```bash
mkdir -p "$a/rngspacedPlots00"
cp "$a/rnghome00/main.lua" "$a/rngspacedPlots00/"
patch -s -F0 -o "$a/rngspacedPlots00/econ.lua" "$a/rngsafePlots00/econ.lua" <"$p/escort_trials/spacedPlots.patch"
while read -r seed seat ms spare; do
    play_farm "$seed" "$seat" rngspacedPlots00
done <"$out/decisions"
python3 -IB "$p/farm_capacity.py" "${args[@]}" --compare-waits --prepare "$a" >"$out/waits"
cmp "$out/decisions" "$out/waits"
while read -r seed seat ms spare; do
    for n in "${counts[@]:1}"; do
        play_farm "$seed" "$seat" "rngspacedPlotsAt${ms}R${n}00"
    done
done <"$out/waits"
python3 -IB "$p/farm_capacity.py" "${args[@]}" --compare-waits --score "$out/wait"
```

The [scorer](../../tools/classic_ai/pilots/recovery/farm_capacity.py)
checks the first differing request, scripts, draw receipts, game
clocks and orders. A request can wait for wood, a builder or a site.
Count paid orders even if a granary never receives food. The column
`used_5m` only counts deliveries in the first five minutes where the
full interval was observed (`mature`). A later granary can receive
the first delivery. The `spent` column counts wood charged immediately
for successful granary orders. Spending by category comes from
periodic reports, with matching endpoints `from_ms` and
`through_ms`. Deliveries and combat losses in each short window
use exact event times and exclude the ending timestamp.

The game tables stop economic and military comparisons at the last
sample shared by both games. Outcome labels follow each game through
its own end or the 150-minute limit. A positive military exchange
means the opponent lost more military resources at list prices.
The full-game combat totals count workers killed by the opponent.
The short windows count all on-map citizen losses. Both exclude
off-map garrison upgrades and fishing boats. The
occupation is the job when the worker came under attack, or the
job at death if there was no recorded hit. `dead_unguarded` counts
deaths with no friendly soldier within ten tiles. `dead_raiders10`
requires at least ten enemy soldiers, armed towers or armed ships
within ten tiles, counted together. These categories can overlap.
