# Paying for Trebuchets while saving for Renaissance

One payment can convert the guns already on a march. At two Catapults
that is 35 wood and 35 gold per gun in the observed games. If the
factory is available, Classic will now pay the full price from its
stock while reserving gold for Renaissance, provided it recently
delivered the gold price in a minute. This lets an assault benefit
from the research before the age changes.

The exception in `42edf84a83` is limited to ordinary land play with
work-based hiring in Middle Ages, at least two convertible Catapults,
and an otherwise affordable Trebuchet investment blocked by the gold
reserve. The live price determines the threshold. A missing balance,
Irrigation commitment, disabled technology, busy producer or refusal
can still prevent a purchase. `siege.convert` records the budget
decision. Check the accepted research command and `line.paid` for
the actual order. A successful order also needs time to finish.

## Fresh comparison

Fixed before starting the new games on 31 December. Compare
`42edf84a83` with `f706dba074` on seeds 61201–61224, Prehistoric,
random civilizations, balanced Low and High by the standard panel
schedule. Use the same paid PGO executable, data and permissions as
the [release comparison](CLASSIC_RELEASE_COLUMNS.md). Run the
previous policy in both seats, then change one seat at a time through
victory or minute 300. Retain the games in which nothing changed.

The immediate questions are whether the research is paid earlier,
whether the guns actually benefit and how much Renaissance moves.
Measure games at the same time, record cases still waiting for the
age and use paired timing only where both reached it. Compare the
formation's fire and losses separately from the whole economy.
Keep raw exchange, production-adjusted exchange, living force,
workers, worker losses, stock growth and map results. For the two
seats combined use the map as one observation, report mean and
median, keep unfinished results at zero and identify interruptions.
The earlier games below are deliberately selected diagnostics and do
not belong to this comparison.

## What happened in game eight

Yellow's first column left with two Catapults, bound for the human
town. They finished as Trebuchets. The exact order of events is a
reason to distinguish when the order was paid, when Classic saw the
new units and which guns did the damage.

| Event | Time in the log |
| --- | ---: |
| Yellow reaches Middle Ages | 84:07.991 |
| Payment for two conversions | 101:42.226 |
| Departure with 30 troops | 102:08.437 |
| Renaissance | 102:38.820 |
| Replacement IDs appear in group 23 | 103:07.584 |
| First recorded damage from the upgraded pair | 104:09.200 |

The [two weapons](results/classic_pace_trebuchets_yellow.csv)
dealt 3,484 and 3,489 damage after conversion, matching the
[game-eight review](CLASSIC_GAME_8.md). Both were eventually
killed by Blue Phalanxes. This game motivated the question and
predates the change.

Run the following against the original log. Use the seat from the
log, which may differ in another lobby.

```sh
python3 tools/classic_ai/upgrade_orders.py ~/game-8.log --seat 3 --catapults
```

`0d5d6b20c3` follows the original weapon, including repeated marches
and any later replacements. It counts each hit under the ID that
actually fired. A weapon can have an impact before the next army
review logs its replacement ID. On 60717 the new gun dealt 130
damage 3.591 seconds before the swap message. Resolve those links
before attributing combat. Blank fields mean the event was not seen.
A missing death record alone cannot prove survival.

## How large is the equipment effect?

Use [the three-tower cases](CLASSIC_TOWER_FIRE.md) with the same
PGO executable and `9f218afc12` battle control. Combine the 96
`classic` controls of the `guarded` set with the 288 cases from
the `upgrades` generator. Both use a 365-second limit. This holds
the tile positions, orientation, seats, opponents and fixed ranks
constant. Change the four or six Catapults, the 35 Phalanxes, or
both. In these deployments the replacement units had the same
listed starting cost as the originals. There is no research wait
or research bill in an equipment-only fight.

```sh
python3 tools/classic_ai/battles/tower_batteries.py upgrades upgrades.json
```

Use the generated file with `--replay` as described in the
[deployment instructions](CLASSIC_TOWER_FIRE.md#reproduce-and-audit).
Each row below covers 96 deployments. Net value includes military
and building losses. A positive change is favorable to the attackers.

| Equipment | Guns lost | All troops lost | Towers taken / 288 | Barracks hit / 96 | Barracks destroyed / 96 | Net value | Median paired gain |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Catapults and Phalanxes | 311 | 3,456 | 121 | 28 | 23 | −149,520 | — |
| Trebuchets only | 147 | 1,863 | 253 | 83 | 78 | 39,965 | 1,942.5 |
| Pikemen only | 160 | 1,344 | 260 | 66 | 60 | 65,050 | 2,140 |
| Both | 92 | 617 | 288 | 92 | 90 | 136,790 | 3,085 |

The distinction matters under pursuit. When the defenders hunted the
attackers, upgrading the escort alone left only 13 barracks destroyed
in 48 fights. Upgrading the guns alone gave 30 and doing both gave
42. Compare deployments within a case in the
[384 battle records](results/classic_pace_trebuchets_battles.csv).
The seats and orientations repeat related formations. These are
controlled mechanics checks, with no independent game-win estimate.

## How often are old weapons still in use?

The [122 seat histories](results/classic_pace_trebuchets_ages.csv)
are the available switched-seat games at the time of diagnosis.
They include both seats of 59801–59821 and 60701–60721, plus 60801
through 60820 seat 1 in order, excluding the interrupted 60815 seat 2.
These are observations from several releases. The 60802 mirror was
interrupted, so its two separate switched-seat games are used here
only to inspect their own orders.

Of the 101 seats that reached Middle Ages, 100 paid for Trebuchets.
Only 40 did so in the first minute. Across Middle Age town marches,
49 of 240 Catapult or Trebuchet places were Catapults. Those were
[47 distinct guns](results/classic_pace_trebuchets_lineage.csv).
Sixteen died as Catapults. There were 26 replacement records with
24 confirmed as Trebuchets and two missing the new type. Nineteen
weapons dealt damage only after conversion, seven both before and
after, 16 only in the original class, and five had no recorded hit.
Some guns are obsolete by the time their target comes into range.

On 60702 P1 and 60712, 60713 and 60716 P2, the
[factory checks](results/classic_pace_trebuchets_factories.csv)
found the gold reserve blocking research on 187 of 232 observations.
On 170 of those 187 there was an idle factory. Actual gold was short
34 times and wood twice. Nine checks were affordable. The
[observer replays](results/classic_pace_trebuchets_probes.csv)
matched 39,584 state checks and 56,869 commands and samples. Each
observation represents a review, so these counts overrepresent
the longest waits.

## Paying from the age reserve

The first six replays use the column policy `1a739fec0e` against
`b3e1a46c8b`. We chose cases with delayed or missing Trebuchets and
used the first four observations above to diagnose the cause. Play
until minute 157 or victory. Extend 60710 P1 through the end to
resolve an apparent failure to reach Renaissance. For a second look
use the eight seats in the available battery histories that paid more
than three minutes after entering Middle Ages. Play through minute
160 or victory using `e2f38e1c85` against `dec522ef8a`. Hold the
opponent and side fixed. Trial patches `592fc9a1bb` and `1b620cef297`
use the same eligibility as the release. Seeds and seats are in the
[pair table](results/classic_pace_trebuchets_pairs.csv).

In every changed game the first different command matched the
conversion decision. All 13 requests were paid immediately.
The order covered two guns in ten games and four in three games.
60809 P2 matched its control all the way to the cutoff. Between
Middle Ages and Renaissance, unconverted Catapult places on town
marches went from ten to four in the first set and from eight to
six in the second. The number of Trebuchet places went from zero
to two and from eight to 16. Departures and sizes can change too.
One fewer Catapult on a march need not mean one more Trebuchet.

The following differences are trial minus control, restricted to the
13 changed games. Timing uses the first accepted payment or actual
arrival in the age. For the first set the five payment pairs exclude
60710, which never paid in the control. All six age pairs remain.
Other metrics start at the first decision and end at the earlier of
the two final samples. That gives 25–65 minutes of follow-up.
`minutes=300` is the label for this common endpoint. The two sets
use different opponents and are shown separately.

| Metric | First 6 mean | Median | Next 7 mean | Median |
| --- | ---: | ---: | ---: | ---: |
| Trebuchet payment in seconds | −721 | −720 | −699 | −713 |
| Renaissance in seconds | +115 | +40 | +72 | +7 |
| Military exchange after 10 minutes | +1,218 | +930 | +385 | −70 |
| Final military exchange | +3,058 | +2,475 | +2,226 | +1,425 |
| Final exchange adjusted for production | +4,832 | +4,382 | +4,288 | +4,007 |
| Workers alive | +13.3 | +10 | +16.7 | +10 |
| Combat deaths among workers | −3.3 | −2 | −7.6 | −7 |
| Troops alive | +4.0 | +6 | +2.7 | +14 |

At ten minutes the second group had a negative median exchange
change. Only three of seven improved. At the common endpoint six
of seven improved and five of seven had more workers. In the first
group all six improved on both measures at the endpoint. The army
can still run short. On 60805 the trial had 41 fewer troops despite
a better exchange. On 60812 it had nine fewer troops, six fewer
workers and an exchange 1,265 worse. Preserve those cases for review.

Two long delays merit follow-up. On 60710 P1 the order to advance
was accepted 498 seconds later. Both sides of the comparison lost,
with the trial surviving about 14 minutes longer. On 60816 P2 the
delay was 453 seconds. At minute 160, the control had 22 workers and
three troops and the trial had 92 and 26. Both had lost more than
130 workers to combat since the purchase. In both cases the actual
research took about 75 seconds once accepted. The delay was before
payment. A minute of recent production is no guarantee of a minute
of future production under attack.

The default follows the demonstrated equipment benefit, earlier
payments and generally better matched outcomes. This selection
cannot establish how often the opportunity occurs or whether it
wins more games. The fresh comparison covers that question.

* [Training, aging and conversion totals](results/classic_pace_trebuchets_units.csv)
  and [individual orders](results/classic_pace_trebuchets_orders.csv)
* [Gun histories on both policies](results/classic_pace_trebuchets_guns.csv)
  and [matched economy and army observations](results/classic_pace_trebuchets_effects.csv)

### Extending the late Renaissance case

Repeat 60816 P2 with only a longer time limit. All 11,246 state
checks and 19,145 recorded commands and samples matched through
minute 160. The two versions then [both lost](results/classic_pace_pikemen_long.csv).
The original lost at 10,173,191 ms. The earlier payment kept the
town in the game to 10,708,421 ms, another 8 minutes 55 seconds.
At 7,876,547 ms the trial dispatched one more column of 30 troops. Neither side of the comparison had a standing army
left by the original loss. The
[extended window](results/classic_pace_pikemen_long_towns.csv)
is a follow-up to the original paired table. It does not change the
fixed endpoint used above.

## Results on the new maps

See [Trebuchets on 24 maps](CLASSIC_UPGRADE_RESULTS.md#trebuchets) for payment timing,
combat, worker losses and the paired results.
