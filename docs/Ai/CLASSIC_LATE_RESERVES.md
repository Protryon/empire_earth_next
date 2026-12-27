# Replacing the army while paying for the next age

The [Copper alarm](CLASSIC_COPPER_ALARMS.md) stopped some towns
from running out of troops. On 3603 the survivors were still in
Dark Age when the opposing army reached World War I. On 3606
they never made Dark Age. Both fought for most of three hours.

## Which budget was using the gold?

At 5,406,965 ms on 3603 the [later alarm](../../tools/classic_ai/pilots/campaign/holdrealm.patch)
bought a Short Sword. Through minute 130 it bought 48 of them.
Their cost was 30 food and 30 iron each. The extra gold went
mainly to replacements in the existing standing army.

| 3603, first alarm difference to minute 130 | Default | Later alarm |
| --- | ---: | ---: |
| Standing Phalanxes | 59 | 93 |
| Standing Bronze Spear Cavalry | 15 | 41 |
| Standing Catapults | 5 | 7 |
| Gold on soldiers | 1,950 | 3,705 |
| Gold on the next age | 1,650 | 0 |
| Gold on improvements | 100 | 195 |

Count the three classes using `army.refill` in that interval.
Each rider costs 60 gold and each gun 150 at list price. The 26
extra riders alone represent 1,560 gold. The last three rows sum
`cp spend` reports from the same period. They include other orders
and can differ from prices on an individual command at a boundary.
Both gold mines generally had six miners. The alarms bought time
to keep fighting, but this town could not sustain those orders and
advance. By minute 140 it still had only two field troops in Bronze.

Before 9,200,000 ms, starting at that first changed purchase, the
trial lost 96 Short Swords. Arquebuses and Musketeers each killed
22. Short Swords recorded only 18 last hits on enemy units. That
comparison includes the original soldiers and ordinary replacements.
It cannot identify each soldier ordered by the alarm. On 3606, from
6,980,165 to 9,100,000 ms, Longbows and Cavalry Archers killed 113
of the 140 Phalanxes lost in the trial. Phalanxes took 12 last hits.
These counts describe why a bigger standing order can fail against
an enemy several ages ahead.

## Applying the Copper rule through Industrial

Select three games with repeated danger while orders were held
against the advance. Add a second opening on 3596. This weights
the map twice and deliberately samples struggling towns. All eight
games lasted three hours. Use `guardbronze` against `holdrealm`
and `twinwatch` against `longwatch`. The latter pair also runs the
[early group search](CLASSIC_OPENING_SURVEY.md#cover-different-sides-of-town).

Across [four first changes](results/classic_late_reserve_alarms.csv),
the first ten minutes had 55 emergency payments instead of zero.
The number of samples with no troops was zero on both sides.
Citizen deaths rose from 79 to 89. The military exchange improved
345, but the towns delivered 848 less excluding wood. Their lead
without wood fell 410.

At [three hours](results/classic_late_reserve_end.csv) citizen losses
fell on three of four starts. Mean and median changes were −17 and
−38. The raw military exchange fell 825 and 1,065. Accounting for
income after excluding added wood stocks, it fell 2,072 and 825.
The corresponding lead changes were −2,079 and −5,122, or −1,583
and −3,521 excluding all wood. Keep the extra alarm experimental.
Investigate the competing purchases directly.

## Holding the cavalry order

When a full reserve is in effect and there are at least six field
troops including paid land trainees, [pass over a rider](../../tools/classic_ai/pilots/campaign/reingold.patch)
whose cost cannot be repaid at the current rates by the projected
advance. The forecast covers at most ten minutes. This restriction
can be caused by any resource the rider costs. The next standing
order can still be filled.

The [actual changes](results/classic_rider_payment.csv) need not be
the first quotes. On 3606 a quote at 6,020,000 ms did not change the
purchase. At 6,122,600 ms the trial passed over a Bronze Spear Cavalry
and bought a Catapult, spending 150 gold instead of 60. The next ten
minutes saw 720 gold in standing orders instead of 1,320 at list
prices. The trial paid for Dark Age at 112.3 minutes. The default
had still not paid by minute 180. On 3603 the same rule pushed payment
from 129.1 minutes back to 157.4 and turned a timeout into a loss.

The [combined rule](results/classic_rider_alarm_end.csv) applies
the same hold on top of the later alarm (`earngold`). The two other
trials start from the default. [Keep a pair](../../tools/classic_ai/pilots/campaign/riderpair.patch)
requires at least two riders of the current type already trained or
in production before deferring the next one. [Space the payments](../../tools/classic_ai/pilots/campaign/goldpace.patch)
only protects gold. When it cannot be replaced in time, allow one
purchase before waiting for income worth twice its cost, at most
ten minutes. Both cavalry and artillery share that timer. Only a
successful standing purchase starts the clock.

| Mean / median change to last common sample | Raw military exchange | Exchange relative to income | Citizen losses | Lead less stored wood | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| Hold the rider | +77 / −965 | +1,301 / +2,182 | −12 / 0 | +281 / −9,022 | −823 / −10,140 |
| Hold and later alarm | +5,358 / +4,160 | +6,668 / +6,541 | −11 / +59 | +5,421 / −7,525 | +5,758 / −13,147 |
| [Keep a pair](results/classic_rider_pair.csv) | −3,246 / −2,008 | −2,408 / −1,060 | −13 / −0.5 | −2,676 / −111 | −2,749 / −136 |
| [Space the payments](results/classic_rider_pace.csv) | −2,268 / −370 | −1,163 / −309 | −22 / −12 | −1,670 / −348 | −307 / −333 |

Use 3596, 3603 and 3606. The pair test also includes 3595, 3599 and
3601. For relative exchange take increases in unused wood out of
income. The combined rule improved military exchange on every map
but lost 13,147 and 15,951 of lead without wood on two. It saved 203
citizens and gained 46,372 on 3606. Every variant also converted
one of the default's timeouts to a loss. Keep all four experimental.

### Reproduce

Compare `guardbronze` with `reingold`, `riderpair` and `goldpace`.
Also compare `holdrealm` with `earngold` for the effect of the hold
alone. For the combined score compare `guardbronze` with `earngold`
using `stone_profile.py`. Use the [purchase tool](../../tools/classic_ai/pilots/recovery/refill_window.py)
on the paired scores. It verifies the tick prefix, the matching
order for the next age and actual training receipts. Leave incomplete
ten-minute outcome windows blank.

```sh
p=tools/classic_ai/pilots/recovery
python3 -IB "$p/refill_window.py" --effects --marker rider "$runs" riders.csv alone.csv on_alarms.csv
python3 -IB "$p/refill_window.py" --effects --marker rider "$runs" pairs.csv pair_test.csv
python3 -IB "$p/refill_window.py" --effects --marker support "$runs" pace.csv spacing.csv
```
