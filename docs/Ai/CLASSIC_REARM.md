# Paying for soldiers while saving for the next age

In [game four](CLASSIC_GAME_4.md) Yellow issued 54 citizen orders
between two military orders 14:48 apart. An idle army, an assigned army
out of reach and a force already lost require different responses.

The [mirrored comparison on 16 more maps](CLASSIC_GATE_RELEASE.md)
found fewer buildings lost and a weaker military exchange under
`bridge`. The extra spending remains experimental.
[Abandoned sites](CLASSIC_FRONTIER_AID.md) have their own dispatch rule.
Here we ask what to buy once the force has already shrunk.

## Three spending rules

Keep ordinary hiring first. Start counting at Bronze in normal games
that use Classic's job-based hiring. When a new advance needs funding,
record the field army and cumulative income. Start with at least
16 armed land units. Only fill an existing request at an idle producer
when the army **including military production** is below half its
starting count. Keep two citizens' worth of food, the usual worker
recovery floor and enough of each resource to pay the actual price.
The ordinary advance reserve must be active in full and at least one
resource more than two windows short. A window is the last 60 AI
updates, about a minute. Check the accepted order and its cost before
debiting the budget.

* `rearm` can spend up to a third of each resource deposited since
  saving began. It pays for one eligible soldier at a time.
* `pace` also estimates when the last required resource will arrive.
  Give a missing income stream a five-window wait and cap longer
  forecasts there too. After each purchase, any resource used must
  already cover the full advance or be expected to recover a window
  before the slowest resource.
* `bridge` permits an earlier response when the army is collapsing.
  Charge each price that fails the timing test to a separate running
  total for that resource. Only add a charge if the result fits
  within one current window of income. There is no recurring refill
  on that account during the same advance. Keep the one-third limit
  too. This bounds spending, not elapsed time to the next age.

## What happened before either side paid?

Match the first changed order to an accepted training command and
the same pending age in both games. Stop at the first payment in
**either** game, ten minutes or the first game end, whichever comes
first. Use only shared observation times, dropping intervals of 31
seconds or more. A troop-minute is one armed land unit present for
one minute, estimated between samples. Different policies can start
at different times. Compare each row with its own control.

The first `rearm` check used 12 maps. The eight with at least one
changed game were reused for `pace` and `bridge`. The next eight
maps were separate. Every map ran with zero and five extra Copper
draws in one rotating seat. Preserve inactive games in map scores.
Different draws on the same map do not count as independent maps.

| Pilot | Changed pairs | More troop-minutes | Troop-minutes | Worker combat deaths | Military exchange |
|---|---:|---:|---:|---:|---:|
| [Rearm](results/classic_rearm_first.csv) | 13/24 | 11/13 | 841 → 1,038 | 74 → 28 | 820 → 765 |
| [Pace](results/classic_pace_first.csv) | 10/16 | 10/10 | 460 → 679 | 20 → 13 | −1,640 → −4,560 |
| [Bridge](results/classic_bridge_first.csv) | 13/16 | 12/13 | 841 → 980 | 74 → 44 | 820 → 2,905 |
| [Rearm, fresh](results/classic_rearm_fresh.csv) | 4/16 | 4/4 | 152 → 315 | 17 → 4 | −1,270 → −1,170 |
| [Pace, fresh](results/classic_pace_fresh.csv) | 4/16 | 4/4 | 102 → 188 | 104 → 117 | 2,595 → 2,370 |
| [Bridge, fresh](results/classic_bridge_fresh.csv) | 4/16 | 4/4 | 152 → 269 | 17 → 19 | −1,270 → −170 |

All three interventions improved the amount of time troops were
present. `bridge` gained troop-minutes in 16 of 17 changed games.
It was less consistent at saving citizens. In the first sample,
the advantage in worker survival before payment depended heavily on
one battle. In the fresh sample, the two additional early worker
deaths coexisted with 123 fewer at the end. Of those, 130 fewer
came from a single game, map 1772 with five draws. The other
15 pairs together account for seven more. A single event late
in one game should not determine a financing rule.

## What happened over the whole game?

For each request to advance to Dark or later, take the longest
interval without an accepted order for a unit other than a citizen
or fishing boat, clipped to the time spent saving. Count it as a
collapse if it lasts at least five minutes, begins with at least
16 armed land units and ends with at most half that number.
An order for one low-value unit can split a long interval, so
read this together with the measured time in the field above.

The lead compares delivered resources after replacement costs on
the last shared economy sample. Average the two draw results on
each map before reporting the median and the mean after omitting
the best map. The final columns sum the changes in each side's
worker combat deaths. Positive means more deaths for that side.

| All positions | Collapses / attempts | Mean lead change | Median map | Mean without best | Our deaths | Their deaths |
|---|---|---:|---:|---:|---:|---:|
| [Rearm](results/classic_rearm_totals.csv) | 21/66 → 4/65 | +1,117 | +268 | +697 | +13 | +59 |
| [Pace](results/classic_pace_totals.csv) | 20/48 → 12/51 | +2,348 | +731 | +1,327 | −33 | +20 |
| [Bridge](results/classic_bridge_totals.csv) | 20/48 → 5/47 | +1,113 | −68 | −748 | −29 | +74 |
| [Rearm, fresh](results/classic_rearm_new_totals.csv) | 6/46 → 1/45 | −999 | 0 | −1,142 | −6 | −15 |
| [Pace, fresh](results/classic_pace_new_totals.csv) | 6/46 → 5/46 | +570 | 0 | −994 | −6 | +22 |
| [Bridge, fresh](results/classic_bridge_new_totals.csv) | 6/46 → 2/47 | +1,232 | 0 | +248 | −123 | −15 |

The cost of waiting mattered too. On 1772 with no extra draws,
`rearm` delayed payment for Dark by 602 seconds. `pace` cut that
delay to 108 seconds and `bridge` to 177. With five draws in the
same position, only `bridge` paid before the cap. Across the first
16 selected starts, `bridge` took the number reaching Dark from
13 to 15 and the number reaching Renaissance from nine to seven.
On the fresh maps that was 11 to 12 for Dark and nine each for
Renaissance.

Use `bridge` for the larger mirrored comparison. The field army
recovers more often than with the strict timing rule, and the
smaller limit curbs repeated use of the scarce resource. Count
changes to the payment time, later age, military cost, citizens and
departures separately from the final economic lead.

## Reproduction

Use the [pinned scripts and overlays](CLASSIC_ROLL_DEVELOPMENT.md)
for `home`, `rearm`, `pace` and `bridge`. All games start in
Prehistoric, use the same Classic opponent and stop at 150 minutes
or an earlier victory. Reuse maps 1713, 1716, 1717, 1720–28 for
`rearm`. For both of the other policies use 1716, 1717, 1720–24 and
1728. Run 1769–76 for all three. Use the usual rotating seat
`1 + floor((seed % 4) / 2)` and offsets 0 and 5. A different
script can change the sequence of subsequent random decisions.

```bash
p=tools/classic_ai/pilots/recovery
for arm in rearm pace bridge; do
    maps=(1716 1717 {1720..1724} 1728)
    if [[ $arm == rearm ]]; then maps=(1713 1716 1717 {1720..1728}); fi
    for sample in first fresh; do
        if [[ $sample == fresh ]]; then maps=({1769..1776}); fi
        label="$work/$arm-$sample"
        python3 -I "$p/copper_frontier.py" "$pilot_bank" "$label" "$arm" "${maps[@]}" --offsets 0 5
        for tool in after forces; do
            python3 -I "$p/copper_$tool.py" "$pilot_bank" "$label/games.csv" "$arm" \
                --reference home --minutes 2 10 20 > "$label/$tool.csv"
        done
        python3 -I "$p/copper_replacements.py" "$pilot_bank" "$label.csv" "$arm" "$label"
        python3 -I "$p/copper_pressure_results.py" "$label-totals" home "$arm" "$label"
    done
done
```

`copper_frontier.py` verifies the first divergence and the spending
receipts. `copper_replacements.py` keeps all the saving episodes and
computes the shorter matched window. `copper_pressure_results.py`
uses each complete position at the final clock and separate fixed
windows beginning with the first changed order.
