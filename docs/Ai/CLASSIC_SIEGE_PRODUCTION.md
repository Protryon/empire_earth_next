# Getting siege weapons to the wall

The [army-size comparison](CLASSIC_SIEGE_PURCHASE.md) follows these
weapons into battle and measures whether the new orders get used.

[Game four](CLASSIC_GAME_4_WALLS.md) had a long-lived Yellow factory
with no training orders. Could Classic buy a ranged weapon, get it
to the fight and actually open a passage? Those are three separate
decisions. The experiments below use the mining release, normal
visibility, Prehistoric starts, a 150-minute limit and Classic on
both sides. These are selected cases for diagnosing behavior.

## A factory with no ranged request

The observer samples an idle, built factory with a remembered enemy
wall or gate, no owned gun reported in the current technology list
and at least one producible, affordable, current ranged weapon.
Count at most once per game minute. This describes what was available
at the observation. Population room, a pending advance, a training
queue or another purchase can still veto the order. Repeated samples
from the same game are correlated.

| Control | Maps | Maps with an opportunity | Minute samples with an opportunity | Also requesting an affordable gun | Also requesting a ram |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 8 | 4 | 116 | 14 | 17 |
| Fresh | 8 | 5 | 110 | 8 | 10 |
| Opposite side on forward tower maps | 7 | 6 | 196 | 17 | 36 |

A ram does not give the army a way to shoot from beyond tower range.
The first four eligible games produced zero accepted long-range siege
orders. The army excludes siege and artillery when picking its usual
favorites and when building up. A unit can still enter through another
request path. On the reverse games the regular AI ordered six, all on
one map. Checking the factory alone would miss most of this.

## Purchases

Use an idle factory from Bronze, a live technology and stock check,
at least three population slots and a recovering economy with the
job-based hiring rule active. The army must have at least 16 units.
A known enemy wall or gate is enough. These first rules do not
require proof the obstacle lies on the next party's path. Count
existing guns across epochs and check production before ordering.
Allow at least five minutes between experimental orders.

* `firstgun` tries one after ordinary hiring, honoring the live
  reserve. Leave an existing request alone.
* `fundgun` can fill an existing request. Allow one new purchase per
  pending advance while at least one resource is over two income
  windows short. Each resource drawn from the reserve can cost at
  most one recent window of receipts.
* `sparegun` requires 32 troops and over twice the incoming threat's
  strength. Protect the limiting resource. If spending into the
  reserve, the resulting shortfall must still be payable a whole
  window before the slowest resource. Cap that forecast at five
  windows. This rule tests both force size and spending.

Each order needs an accepted, single-unit receipt at that time and
technology. For the reserve experiments reconstruct its resource price
from the immediate stock change. The next experiment, `twingun`,
allows a second piece after the first finishes. Limit that exception
to one existing gun and wait at least 45 seconds between orders.

### Ordinary opponents

Run each policy on the same nine positions selected by the **control**
opportunity, including unchanged cases. Lead compares delivered
resources after replacement costs against the opponent at the last
common sample. Positive death counts mean more workers lost in
combat. Army and death differences are totals. Each map gets one vote.

| Policy | Orders changed | Mean lead | Median map | Mean without best | Own deaths | Enemy deaths | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | 5/9 | −1,539 | 0 | −1,874 | +18 | −70 | −73 |
| Reserve | 8/9 | −6,884 | −2,672 | −9,036 | +119 | −96 | −165 |
| Spare | 6/9 | −307 | 0 | −1,802 | +20 | +40 | −86 |

Seed 1780 ended in a win around minute 140 with the reserve rule and
minute 136 with the spare rule. The capped control also won when
continued to minute 162. No extra win in that case. The reserve
rule's military exchange improved by 2,185 in total despite the
economic losses. The early purchases deserve a more specific trigger.

See the [first four](results/classic_artillery_initial.csv),
[fresh five](results/classic_artillery_fresh.csv) and
[combined comparison](results/classic_artillery_first_totals.csv).
The same cuts for the reserve are [original](results/classic_artillery_reserve.csv),
[fresh](results/classic_artillery_reserve_fresh.csv) and
[combined](results/classic_artillery_reserve_totals.csv). The spare
rule has [games](results/classic_artillery_slack.csv),
[orders](results/classic_artillery_slack_orders.csv) and
[totals](results/classic_artillery_slack_totals.csv).

### Against an opponent using forward towers

Take the seven games with an actual [forward tower order](CLASSIC_FORWARD_TOWERS.md).
Make the attacker the candidate, retaining both civilizations, players
and placements. Replay that position before buying guns. All seven
match in simulation ticks and game actions after removing only the
diagnostic prints. Use the six with an opportunity on the attacking
side.

| Policy | Orders changed | Mean lead | Median map | Mean without best | Own deaths | Enemy deaths | Army |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| First | 3/6 | +5,934 | 0 | +10 | −26 | +25 | +1 |
| Reserve | 5/6 | +8,299 | +450 | +3,109 | +16 | +40 | +130 |

In the six [reserve pairs](results/classic_artillery_reverse_reserve.csv)
the enemy lost 11 completed wall sections and ten guard towers to the
attacker, up from seven and three. The [first purchase](results/classic_artillery_reverse.csv)
depends heavily on 1716. These positions change the purchasing player
and select for a defense that actually fired the new placement rule.
The reversal in results cannot by itself establish that towers make
buying a weapon profitable. The next comparison should fix the
attacker and vary the defense on the same maps.

## Following the guns

Use the passive five-second gun log only after checking the simulation
ticks and command stream against the uninstrumented purchase. An ID
can change on upgrade. Treat rows as observed IDs. Count successful
training orders from their receipts and damage from actual combat
events. The [initial](results/classic_artillery_early.csv),
[fresh](results/classic_artillery_new.csv) and
[reverse](results/classic_artillery_guns.csv) traces include time
to a party, aims, kills and last hits.

On 1724 a Trebuchet was repeatedly assigned a 20,000-HP gate. There
were 28 hits for 14,700 damage within two tiles and **zero hits
recorded on the aimed ID**. A multi-tile gate has several IDs and
there are adjacent walls. The [shot records](results/classic_artillery_fire.csv)
keep this nearby damage separate. The gate remained. When choosing
an ordinary wall on the approach first, the same gun delivered
[20 direct hits for 9,988](results/classic_artillery_gap.csv) and
got the last hit on that section. A [second case](results/classic_artillery_gap_free.csv)
on 1713 removed a different section. Neither receipt proves that a
single soldier got through.

### Why a gun in the army can still be on its own

On four [ordinary](results/classic_artillery_spacing.csv) and two
[reverse](results/classic_artillery_spacing_reverse.csv) games the
observer recorded 1,834 gun samples in a land assault, raid or push.
In 1,385 the party saw a tower or wall near its center. Classify
these once, in order.

| Observed situation | Samples |
| --- | ---: |
| No tower and no wall across the line to the objective | 358 |
| Fewer than three armed escorts within six tiles of the gun | 509 |
| A tower can match the gun's range within half a tile | 0 |
| Armed mobile enemies in the search circle | 345 |
| Remaining opportunities for an escorted shot | 173 |

In 135 of the 509 separated samples, at least three escorts were still
within twelve tiles. In 316 of the 345 mobile cases even the closest
opponent was over six tiles from the gun. On 1716 alone, 305 of 350
nearby samples fell into the separated category. This makes closing
up before contact and distinguishing an approaching sortie from a
distant soldier useful next tests. One slow battle can contribute many
samples. See the [reproduction steps](CLASSIC_ROLL_DEVELOPMENT.md#gate-and-factory-observations).

The [escort study](CLASSIC_ESCORT.md) follows up with an actual
breach, a separate infantry attack, cavalry charging the battery
and an approach resumed from two checkpoints.
