# Classic defense after fixing the fishing count

**Keep the crew's tower target, the land patrol correction and the
fishing fix.** The results support those specific changes. They
also show where Classic still fails to protect its citizens.
Buildings lost fell on 12 of 16 maps. Losses in the worst minute
fell by 21% in aggregate. Total collection fell by 1.9% and there
was no gain in wins. Repair policy is still the original one.
The [follow-up tests](CLASSIC_OUTPOST_REPAIRS.md#checking-the-rule-on-two-more-maps)
show what could go wrong when workers stopped repairing distant
walls. The [reload fix](CLASSIC_SAVE_SCHEDULING.md#uninterrupted-games)
preserved all 305,976 checks and the 64 rows below on a repeat
of the 32 changed starts.

## Results from both starting positions

The [64 rows](results/classic_territory_release.csv) cover 16 maps and
48 games. Both sides played Classic. We reused the 16 control
games, then played the changed scripts in each seat separately.
The two control rows on a map describe the same game. The table
compares the seat that changed to that same seat in the control,
with the opponent fixed. A time limit counts separately. Every
other quantity uses the last 30-second sample shared by all
three games on the map.

| Measure | Seat one | Seat two | Both positions |
| --- | ---: | ---: | ---: |
| Wins / losses / time limits | 3/3/10 → 3/3/10 | 3/3/10 → 3/3/10 | 6/6/20 → 6/6/20 |
| Reached Bronze | 13 → 13 | 13 → 13 | 26 → 26 |
| Reached Dark | 9 → 11 | 10 → 10 | 19 → 21 |
| Land citizen losses, all causes | 1,743 → 1,378 | 1,185 → 1,440 | 2,928 → 2,818 |
| On-map land losses credited to the enemy | 1,476 → 1,105 | 849 → 1,124 | 2,325 → 2,229 |
| Within 12 tiles of town | 522 → 400 | 281 → 322 | 803 → 722 |
| 13 to 24 tiles | 698 → 445 | 393 → 508 | 1,091 → 953 |
| 25 tiles or farther | 256 → 260 | 175 → 294 | 431 → 554 |
| Killed on the move | 1,158 → 796 | 632 → 801 | 1,790 → 1,597 |
| Sum of each position's worst minute | 293 → 178 | 181 → 196 | 474 → 374 |
| Fishing boats lost | 242 → 286 | 336 → 243 | 578 → 529 |
| Buildings lost | 616 → 463 | 637 → 689 | 1,253 → 1,152 |
| Soldiers lost | 2,498 → 2,470 | 2,256 → 2,410 | 4,754 → 4,880 |
| Cost of those soldiers | 203,035 → 191,065 | 178,815 → 177,820 | 381,850 → 368,885 |
| Military exchange | −24,220 → −19,620 | +24,220 → +14,830 | 0 → −4,790 |
| Land workers left | 2,682 → 2,685 | 2,903 → 2,844 | 5,585 → 5,529 |
| Gathering, including boats | 2,373 → 2,657 | 2,779 → 2,536 | 5,152 → 5,193 |
| Soldiers left | 875 → 994 | 788 → 768 | 1,663 → 1,762 |
| Army strength | 4,966,268 → 5,120,587 | 4,453,188 → 5,912,029 | 9,419,456 → 11,032,616 |
| Raids sent | 148 → 180 | 162 → 128 | 310 → 308 |
| Resources gathered | 1,486,987 → 1,515,291 | 1,559,466 → 1,473,625 | 3,046,453 → 2,988,916 |
| Last five minutes | 81,557 → 91,229 | 87,610 → 82,666 | 169,167 → 173,895 |
| Net resource advantage | −121,699 → +49,164 | +121,699 → −21,357 | 0 → +27,807 |

The distance bands describe where a citizen died relative to the
town at the time. Some distant sites have towers, walls or troops.
A short walk can still cross an exposed area. The combat rows
use the last attacker on each casualty and exclude workers taken
off the map. A stale attacker can still get credit.

### Economic and military tradeoffs

- **Production.** The total shortfall of 57,537 consisted of
  61,450 less wood, 10,139 less food and 4,983 less stone, offset
  by 11,814 more gold and 7,221 more iron. Fishing supplied 8,462
  less food in these starts. Most games did not reach Imperial.
  The [fresh epoch tests](CLASSIC_FISHING_UPGRADES.md#starting-in-each-epoch)
  answer the separate question of whether the dock works after an
  upgrade.
- **Military.** Classic lost 126 more soldiers. Replacing them
  at list prices would cost 12,965 fewer resources, but the enemy
  saved 17,755 on its losses, worsening the military exchange by
  4,790. The surviving army was 17.1% stronger in aggregate.
  [Net advantage](../../tools/classic_ai/exchange.py) compares
  resources gathered less lost worker, military and support unit
  costs against the opponent. It excludes building costs. Net
  advantage rose on eight maps and fell on eight.
- **Progression.** Both versions reached Bronze in the same 26
  positions. The median difference on those pairs was 69 seconds
  earlier for seat one and 162 seconds later for seat two.
  Two additional towns reached Dark. On 344 the second seat ran
  out of time after winning the control, while on 356 it won
  after timing out in the control.

Here each row uses the earlier of that minute and the shared
cutoff. Values are changes summed across both positions. A positive
number in the loss columns means more casualties or destruction.

| Through minute | Land losses | Buildings lost | Gathering | Soldiers left | Gathered | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 90 | +34 | −24 | −425 | +99 | −28,157 | −56,602 |
| 120 | −77 | −80 | −14 | +237 | −42,560 | −36,243 |
| 150 | −110 | −101 | +41 | +99 | −57,537 | +27,807 |

### Which maps carried the result

Land losses fell on nine maps and rose on seven. **On 345 alone
the two positions saved 130 land workers.** Without that map, land
losses rose by 20. Buildings lost still fell by 49. Without the
four maps which drove the [first seat's large gains](CLASSIC_TERRITORY_VALIDATION.md#sixteen-fresh-starts)
(345, 346, 352 and 356), land losses rose by 97, buildings lost rose
by 15 and net advantage fell by 95,873. These exclusions were chosen
after seeing the results and measure sensitivity.

The second seat alone lost 82 more distant citizens on 349 and 63
more on 352. Across both seats on those maps the increase was 159.
The other 14 maps together saved 36 distant citizens. Before trying
a general policy on when to replace miners, it matters whether the
victim was working a mine, repairing a wall or already withdrawing.
The [order investigation](CLASSIC_OUTPOST_REPAIRS.md) traced 76
distant deaths on these two maps to workers last sent to a small
set of walls and gates.

## Isolating the fishing change

Compare the release with the [previous two-seat result](results/classic_territory_both_seats.csv).
Both candidates include targeted towers and the patrol correction.
The only script change between them is `087a0d716f`. We replayed
all 32 positions from the beginning and checked all 305,976 new
communication ticks for gaps. On 28 positions the entire checksum
trace and all game and AI events except profiling matched.
Four changed.

| Map and seat | Matching ticks before the first difference | First different order or timing |
| --- | ---: | --- |
| 345, two | 9,771 | A citizen order after Imperial went away. [The hiring cycle](CLASSIC_FISHING_UPGRADES.md#following-the-same-town-through-imperial) ended. |
| 347, one | 8,324 | Two soldiers attacked the same target 1.026 seconds earlier. The victory took longer. |
| 355, one | 10,044 | The order of a move and an attack differed before the first checksum change. |
| 359, one | 9,108 | One soldier attacked the same target 1.026 seconds earlier. |

The other three games changed before Imperial. Do not attribute
their differences to fishing income. The first difference on 347
was after the comparison cutoff at 106:30. On 355 and 359 combined
the changes saved one land worker. On 345 alone seat two lost 178
fewer land workers than before the fix. This accounts for the move
from 2,997 to 2,818 total land losses.

The [scheduling investigation](CLASSIC_SAVE_SCHEDULING.md) located
the first differences in the number of military groups processed
per update. It also found and fixed a separate reload failure on
359 with identical scripts.

## Reproduction

Use the [frozen duel tools and three script directories](CLASSIC_FISHING_UPGRADES.md#reproducing-the-reports).
The Low runs use the `33962617ba` Linux executable, Small Continental,
Medium, no cheats, random civilizations, the usual Classic manifest
and Prehistoric starts. This manifest allows both AIs full map
knowledge and garrison fill. `80fcb09bd5` supplies the unchanged
opponent and the two control players. The tested scripts in `fleet`
are from `087a0d716f`. Use the same executable and data on both
sides of every comparison. Adjust `--jobs` for available memory.

```bash
python3 -I "$scripts/local_bank.py" "$trial/release" \
    --exe "$exe" --incumbent "$base" --candidate "$fleet" \
    --seeds {344..359} --seconds 9000 --random-civ --jobs 16
for seed in {344..359}
do
    python3 -I "$scripts/local_duel.py" "$trial/return/$seed" \
        --exe "$exe" --incumbent "$base" --candidate "$fleet" \
        --candidate-seat 2 --random-civ --seed "$seed" --seconds 9000
done
python3 -I tools/classic_ai/territory_rows.py --bank fleet "$trial/release" \
    --swap fleet "$trial/return" --seeds {344..359} > "$trial/release.csv"
cmp docs/Ai/results/classic_territory_release.csv "$trial/release.csv"
```

For the totals alone, use the [two-seat calculation](CLASSIC_WORKER_TESTS.md#changing-the-other-seat)
with `docs/Ai/results/classic_territory_release.csv` and policy `fleet`.
For the earlier time points, read each game's series with `local_duel.read`
and take the minimum of twice the requested minute and the three
last sample indices on that seed. Use this index for all three
calls to `local_bank.position`, then `territory_rows.orient` for
each seat. Count the control once from each perspective.
