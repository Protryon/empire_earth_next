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
