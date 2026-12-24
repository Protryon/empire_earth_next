# Classic covers the approach to a gate

Classic now puts a requested guard tower on the enemy side of a
defended wall when it can cover the entrance from there. In the
[playtest](CLASSIC_GAME_4_WALLS.md), the human's towers intercepted
raiders outside the gate. That gave the defenders time to respond
and the builders room to work.

## Placement in ordinary play

* Start in Copper. Skip Deathmatch, islands and planets. Keep the
  existing tower requests, prices, range research and build limits.
  A request for a specific work crew retains priority.
* A general request can cover an uncovered gate within 30 tiles of
  home before the AI adds another tower near a resource. Search
  nearest first. For a gate selected by the ordinary search, keep
  an existing choice on the enemy side.
* Infer the wall direction from at least two other built pieces
  within six tiles. A tie, a town on the line, or no known enemy
  town beyond it leaves the original search available.
* Search both sides of the road, three to four tiles out from a
  straight wall or two to three diagonal steps. Check range to
  the gate, spacing, visible threats, remembered armed buildings,
  access and room to build. Skip places where construction has
  repeatedly stalled. Trace the choice as `fort.face`.

The [placement tests](../../tools/classic_ai/tower_gate_tests.lua)
exercise both wall orientations, both diagonals, fallback and
the request for a particular crew. The
[repair and reinforcement trials](CLASSIC_FORWARD_TOWERS.md)
remain separate.

## Did the tower actually fire?

The [orders](results/classic_gate_roll_orders.csv) cover 34 games on
12 maps through the matched observation time. All 56 choices came
from general requests. The AI paid 9,287 stone and started all 56,
at distances of 3.16 to 4.47 tiles from the gate. Twenty different
towers dealt 18,372 damage on 926 hits. Nineteen got at least one
kill, 73 in total. One completed tower and four foundations fell.
For 32 others the records establish a start but leave completion
unknown. Some of the 90 repair commands can be help with construction.

The [analyzer](../../tools/classic_ai/pilots/recovery/copper_gate_posts.py)
checks the normal points away from home, the build command, class
and stone payment. It follows each foundation by ID. A shot, kill
or explicit completed loss proves completion. A nearby tower gets
no credit for another tower's shot. A projectile may still land
after its source falls. The 53 kills in `cp unit.death` have
explicit last attacker IDs. Matching `next.death` to the final hit
on the same victim in the same tick adds 20 citizen kills. The
army and economy comparisons already accounted for worker losses.

## Same openings, two independent decisions

Use the [draw protocol](CLASSIC_ROLL_PROTOCOL.md) with Classic on
both sides, starting in Prehistoric. On each of 16 fresh maps
(1793–1808), play each seat with 0, 1, 5 and 10 extra draws on
entering Copper. Compare each trial separately with the same 128
controls. This required 384 starts before extensions. The ordinary
[gate controls](results/classic_gate_roll_controls.csv) and
[replacement controls](results/classic_rearm_roll_controls.csv)
matched across seats for 150,517 ticks and 918,657 player-one events.

`screenwall` changes placement. [`bridge`](CLASSIC_REARM.md) lets
a depleted force use part of an income window to replace soldiers
while saving for an age. It leaves placement alone.

Use a common observation time within each pair, so the controls can
have different measured totals across the two comparisons. For each
side subtract the listed cost of lost workers, troops and support
from deliveries. The lead is our balance less theirs. Military
exchange counts just enemy military cost lost less our own. Keep the
living army and citizen deaths separate. The median below is the
median of 16 map means. The last column recomputes the average while
omitting each map in turn.

| Trial and metric | Mean change | Median map | Maps up / down | Range without one map |
| --- | ---: | ---: | ---: | ---: |
| Placement, lead | +1,278 | 0 | 7 / 6 | +727 to +1,477 |
| Deliveries | +815 | +70 | 8 / 5 | +541 to +938 |
| Citizens killed in combat | −0.74 | −0.25 | 5 / 8 | −0.93 to −0.39 |
| Military exchange | +95 | 0 | 7 / 6 | +7 to +152 |
| Workers alive | +1.34 | +0.25 | 8 / 4 | +0.83 to +1.59 |
| Army alive | −0.82 | 0 | 7 / 6 | −1.84 to +0.62 |
| Replacement spending, lead | +137 | 0 | 6 / 5 | +80 to +230 |
| Citizens killed in combat | −0.42 | 0 | 6 / 5 | −0.76 to +0.16 |
| Military exchange | −201 | −57 | 3 / 8 | −288 to −94 |
| Workers alive | +0.73 | 0 | 7 / 4 | +0.28 to +1.24 |
| Army alive | +0.14 | 0 | 5 / 6 | −0.35 to +0.53 |

**Placement becomes the default.** Across all pairs the AI lost
95 fewer citizens in combat. Its army strength at the matched time
was 3.5% lower. Its towers killed an additional 12,375 in enemy
military value across the set. This includes all towers and all
subsequent effects. It is separate from the 73 direct kills.

The [placement games](results/classic_gate_roll_games.csv)
changed orders in 39 pairs. Three first changed after the scoring
cutoff. Of the other 36, the median gain was 548. In 34 with a
recorded placement it was 714. In 1795 seat one and 1800 seat two,
both with ten extra draws, a late attack or move was absent without
a placement. Keep both in the comparison. Their combined effect on
the total lead was −2,965. The reason for those two order changes
is unresolved. On 1797 seat one with five extra draws the same
builder, class and new ID concealed the different location in the
command summary. The placement and tick difference came first.
See [all metrics](results/classic_gate_roll_spread.csv) and
[the influence of individual games](results/classic_gate_roll_influence.csv).

At 150 minutes the control had 24 wins, 24 losses and 80 unresolved.
Placement had 22 wins, 24 losses and 82 unresolved. The two slower
wins finished at 163:16 and 152:50 on the longer runs. Neither side
won an extra game. Unresolved games remain unresolved.

**Keep replacement spending experimental.** In the
[other comparison](results/classic_rearm_roll_games.csv), 48 pairs
changed before scoring. Their median lead change was −82. The AI
lost 118 fewer buildings including barriers. It also lost 25,780
in relative military exchange and finished with only 18 extra
soldiers across the entire set. Removing any one map leaves a worse
exchange. The two extra losses by 150 minutes were control losses
on extension too. Each side ended with 24 wins, 26 losses and 78
unresolved. See [the full comparison](results/classic_rearm_roll_spread.csv)
and [sensitivity](results/classic_rearm_roll_influence.csv).
The earlier rebound in field strength is useful evidence for
training replacements. The next question is what those arriving
soldiers do before committing more income.

## Check the release scripts

The broad comparison uses the mining release `d0bfe824d1`. Check the
actual default against `2ae216e249` in [six pairs](results/classic_gate_native.csv)
selected for prior activity. Use ordinary scripts without the draw
marker or the observer. The release shares the gate ordering code,
checks both coordinates of the enemy town and skips stalled sites.
Only `build.lua` changes. In every pair the first differing order
was at the time of the first placement. The
[eight starts](results/classic_gate_native_posts.csv) include four
confirmed firing towers, 397 hits and 16 kills including four
citizens. Both versions had
two wins and four time limits. These selected cases check that the
code runs as intended. They give no independent estimate of win rate.
Two [save resumes](results/classic_gate_native_reload.csv) on 1800
matched for all 12,725 remaining ticks.

## Reproduction

Use the [two trial recipes](CLASSIC_ROLL_DEVELOPMENT.md#gate-and-factory-observations)
and the [replacement trial](CLASSIC_REARM.md) with `home`,
`screenwall` and `bridge` on the mining release. Use the 9,000 second
runs in `${bank}1` and `${bank}2`. Extend a side that alone hit
the limit from the same start into the corresponding `_long` bank
for up to 18,000 seconds. Use the current tools to check the traces.

```bash
p=tools/classic_ai/pilots/recovery
for a in screenwall bridge; do
    for s in 1 2; do
        for ((n=1793; n<=1808; n+=2)); do
            python3 -I "$p/copper_confirm.py" score "${bank}$s" "$s" "$n" "$((n+1))" --trial "$a" \
                --longer "${bank}${s}_long" > "$work/$a-$s-$n.csv"
        done
    done
    python3 -I "$p/copper_confirm.py" join "$a" "$work/$a" "$work/$a"-[12]-*.csv \
        --seeds {1793..1808} --controls "${bank}1" "${bank}2"
done
python3 -I "$p/copper_gate_posts.py" "$work/screenwall" "${bank}1" "${bank}2" "$work/posts.csv"
```

For the release check use 1798 in both seats, 1800 and 1801 in
seat one, and 1794 and 1799 in seat two. On 1800 verify checkpoints
at 3,425,000 and 3,700,000 milliseconds.
