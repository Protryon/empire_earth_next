# What if a returning gatherer gets two minutes to finish?

**Keep the normal reassignment rule.** More workers delivered
within two minutes when we protected their job. By five minutes
fewer delivered, and they brought back 116 fewer resources.
The median map gained 3,743 in lead but the average fell 218.
The new rule lost more soldiers by value and 148 extra citizens
in total. Most of the direct harm came from keeping woodcutters
on their original job.

## Compare the same worker

The [prior study](CLASSIC_RETURN_TO_WORK.md) found many workers
whose new order after a militia withdrawal was interrupted
before they could make a deposit. The [pilot](../../tools/classic_ai/pilots/recovery/roll-resumejob.patch)
records the time of each successful militia move from Copper
onwards outside Deathmatch. For the next 120 seconds the economy
leaves the last worker on a resource list alone if actively
gathering and not waiting for a slot. This ends the transfers
from that list for the current pass. Danger orders still work.
A new withdrawal restarts the clock.

Use Classic versus Classic from Prehistoric on Low Continental,
random civilizations and `7284b8dc55`. Follow the [registered
test](CLASSIC_ROLL_DEVELOPMENT.md#give-a-returning-gatherer-time-to-finish)
on 1649–1656, rotating seats across maps. The first eight
comparisons at zero and five extra Copper draws on 1649–1652
had six first changes, all woodcutters. They delivered 75
resources normally and 30 with the pilot in five minutes.
Complete the four draws on eight maps to include other jobs.
The [32 pairs](results/classic_roll_return_job_games.csv)
include those first eight. Each map uses its last common
sample across the two policies and all four draws.

The [reader](../../tools/classic_ai/pilots/recovery/copper_return_job.py)
matches the first skipped stop to the same worker, prior job,
target, withdrawal time and prior receipts. It checks the
ordinary stop succeeded. All 26 changed pairs had five full
minutes after the first change. None of the 26 workers had
delivered anything since withdrawing. Seven ordinary stops
were immediately followed by an order to gather from the
very same target. All seven involved wood.

| [First change and following five minutes](results/classic_roll_return_job_first.csv) | Ordinary | Grace period |
|---|---:|---:|
| Workers depositing by minute two | 2 | 5 |
| Resources from those workers by minute two | 30 | 75 |
| Workers depositing by minute five | 21 | 18 |
| Resources from those workers by minute five | 465 | 349 |
| From the 20 starting on wood, any resource | 420 | 274 |
| From the other six, any resource | 45 | 75 |
| Stop orders including the first | 53 | 28 |
| Further withdrawals of the same worker | 25 | 21 |
| Deaths of those workers | 1 | 0 |
| Citizen deaths across the town | 61 | 50 |
| Total deliveries across the town | 89,678 | 89,965 |
| Wood | 24,953 | 25,564 |
| Gold and iron | 21,851 | 21,224 |

Four first workers delivered more, eleven less and eleven
the same. The gains on other jobs cover only three workers
on food, two on iron and one on stone. On 1656 P1 +5,
the ordinary AI sent another worker to mine 250 in the
same turn it released the miner. The released worker
delivered nothing in five minutes. With the pilot they
delivered 15 iron. Check [miners and repeated tree
orders separately](CLASSIC_ROLL_DEVELOPMENT.md#a-returning-miner-and-a-repeated-tree-order).

Over the full matches the [withdrawal counts](results/classic_roll_return_job_selections.csv)
also changed. With [five minutes to follow each return](results/classic_roll_return_job_returns.csv),
2,755 of 4,708 ordinary withdrawals led to a delivery
(58.5%), compared with 2,928 of 5,081 (57.6%). The next
command after an early gathering job and before a deposit
was a stop 821 times with ordinary play and 579 times with
the pilot. These windows can overlap. They describe play
after the two histories have diverged.

## What happened to the towns?

| [Matched totals](results/classic_roll_return_job_games.csv) | Ordinary | Grace period |
|---|---:|---:|
| [All deliveries](results/classic_roll_return_job_supplies.csv) | 2,976,247 | 2,994,891 |
| Enemy deliveries | 3,106,801 | 3,080,896 |
| Military exchange | +27,935 | −24,080 |
| Workers left | 3,754 | 3,776 |
| Troops left | 1,291 | 1,494 |
| [Completed buildings lost except barriers](results/classic_roll_return_job_structures.csv) | 738 | 798 |
| Among these, farms | 367 | 424 |
| Enemy completed buildings lost except barriers | 747 | 745 |
| [Citizen deaths](results/classic_roll_return_job_food_food.csv) | 1,589 | 1,737 |
| With high food production on staffed farms | 710 | 815 |
| Without it | 879 | 922 |
| Bronze / Dark / Middle / Renaissance by cutoff | 27 / 26 / 20 / 14 | 28 / 26 / 22 / 14 |

The [delivery lead after losses](results/classic_roll_return_job_influence.csv)
rose 1,591 on the ordinary draw. Across draws the mean fell
218, the median map gained 3,743 and the median pair tied.
Among the 26 pairs that changed orders, 12 gained and 14
lost, with a median loss of 1,937. The average weakest score
on each map fell 3,912. Five map means rose, one tied, and
two fell by 14,768 and 17,615. Leaving out one map at a time
gave −1,887 to +2,267. The military exchange worsened and
more citizens died under every single map omission. The
army increased in head count under each omission too.

The [food split](results/classic_roll_return_job_food_summary.csv)
shows 105 more citizens died in surplus and 43 more outside
it. The latter combines 109 fewer in Copper with 152 more
later. [Valuing surplus food at half or zero](results/classic_roll_return_job_results.csv)
on both sides moves the average to +134 or +487. At zero,
the median [paired gain](results/classic_roll_return_job_pairs.csv)
is −684. Neither average is stable to leaving one map out.

At minute 150 the pilot had one win, four losses and 27
timeouts. Ordinary play had four losses and 28 timeouts.
On 1656 P1 +5 the pilot won in 145 minutes. The
[control extension](results/classic_roll_return_job_extensions.csv)
reproduced 10,544 ticks and 78,356 gameplay events, then
won at minute 226. The rule accelerated a win on this draw.
The count of known winners ended the same.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the definition of `game`, with a fresh working
directory and the [guided binary](CLASSIC_GUIDED_BUILDS.md).
Use Lua 5.4 for the isolated script test.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm resumejob roll-resumejob
lua5.4 "$p/return_job_tests.lua" "$work/arms/rngresumejob00"
for n in {1649..1656}; do
    for off in 00 01 05 10; do
        for tag in home resumejob; do
            game "$work/repeat" "rng$tag$off" "$n" "$((1 + n % 4 / 2))" 9000
        done
    done
done
game "$work/repeat_long" rnghome05 1656 1 18000

bank="$work/repeat"
out="$work/jobsAll"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1649..1656} --offsets 0 1 5 10 \
    --arm home --arm resumejob:econ,militia --versus home
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" home resumejob > "$out/extensions.csv"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial resumejob
python3 -I "$p/copper_return_job.py" "$bank" "$out"
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed --both
python3 -I "$p/copper_supplies.py" "$bank" "$out" --payments --crews
python3 -I "$p/copper_surplus.py" "$out" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_food_losses.py" "$out/food" --study post "$bank" "$out/games.csv" home -
python3 -I "$p/copper_returners.py" "$bank" "$out"
cmp "$work/jobsAll/games.csv" docs/Ai/results/classic_roll_return_job_games.csv
cmp "$work/jobsAll/influence.csv" docs/Ai/results/classic_roll_return_job_influence.csv
cmp "$work/jobsAll/extensions.csv" docs/Ai/results/classic_roll_return_job_extensions.csv
cmp "$work/jobsAll/first.csv" docs/Ai/results/classic_roll_return_job_first.csv
cmp "$work/jobsAll/structures.csv" docs/Ai/results/classic_roll_return_job_structures.csv
cmp "$work/jobsAll/supplies.csv" docs/Ai/results/classic_roll_return_job_supplies.csv
cmp "$work/jobsAll/results.csv" docs/Ai/results/classic_roll_return_job_results.csv
cmp "$work/jobsAll/pairs.csv" docs/Ai/results/classic_roll_return_job_pairs.csv
cmp "$work/jobsAll/returns.csv" docs/Ai/results/classic_roll_return_job_returns.csv
cmp "$work/jobsAll/selections.csv" docs/Ai/results/classic_roll_return_job_selections.csv
cmp "$work/jobsAll/food/summary.csv" docs/Ai/results/classic_roll_return_job_food_summary.csv
cmp "$work/jobsAll/food/food.csv" docs/Ai/results/classic_roll_return_job_food_food.csv
```
