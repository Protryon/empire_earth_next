# From pikes to gun infantry

After the [first mixed batteries](CLASSIC_BATTERY_ORDERS.md) shipped,
Classic still let the favorite soldier draw and unfilled formation
slots keep an older weapon in production. The same army could call
for replacements with Arquebusiers and order dozens of Halberdiers.

## One choice at the time of purchase

[Purchasing](../../data/ai/classic_lua/purchasing.lua) prefers an
unlocked Arquebusier in Renaissance, Musketeer in Imperial and
Grenadier in Industrial. If the next upgrade is missing it searches
back to Renaissance for a class that can still be produced. No
eligible class leaves the old selection available. The rule ends
when World War I starts.

Dispatch gets a chance to assign existing troops first. After that
the planner changes the remaining spear, sword, bow and old mounted
slots, releases unpaid ordinary orders for them and reconciles each
mission against paid recruits and open orders. A new era cannot
charge for the same slot twice. Existing veterans keep serving and
accepted orders finish. The emergency response to artillery can still
use lancers. The standing force, counter selection, siege engines,
mounted guns, specialists and support have other jobs.

The [ledger test](../../tools/classic_ai/gunpowder_tests.lua) includes
two paid Halberdiers, a pending home defense, an attack order, shared
gun infantry, a specialist and a Bombard. A second reconciliation
must leave the bill unchanged. A home alert can release the attack's
bill without taking the defense's recruits.

## What the town actually paid for

Use the [seat results](results/classic_gun_line_panels.csv),
[training](results/classic_gun_line_payments.csv) and
[battery activity](results/classic_gun_line_departures.csv).
The files have the same 68 pairs in the same order. Each pair uses
the last common sample. A short game can give the same control
different totals in different comparisons.

[gun_payments.py](../../tools/classic_ai/pilots/recovery/gun_payments.py)
counts the accepted quantity from actual orders. The infantry
columns cover the interval from the first Renaissance or later
sample up to the first World War I or later sample or the cutoff.
There can be up to one sample of uncertainty at a boundary. The
soldier denominator is game data category 5. The line counts the
three regular gun infantry classes. Poles count Pikemen and
Halberdiers. The older family count includes poles, swords, bows,
Vikings and older mounted lines. The two columns overlap.

| Panel | Soldier orders | Gun infantry | Poles | Older families | Cuirassiers | Siege in gun ages |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Eight late opportunities before | 1,603 | 450 | 493 | 761 | 99 | 21 |
| Same eight with both changes | 1,176 | 1,033 | 0 | 0 | 40 | 32 |
| Ten later starts before | 1,535 | 510 | 231 | 601 | 126 | 42 |
| Same ten with both changes | 1,134 | 923 | 0 | 0 | 55 | 40 |

The first pilot on four maps stopped the 229 pole orders. It still
bought 117 soldiers from other older families, including Knights and
bows. Keeping these old orders out of the regular queue also freed
producers and reduced the chance of buying obsolete roles.

## Why a gun still missed the attack

An idle factory could be first in the queue and lose the iron from
every delivery to a cheaper infantry order. Count the unpaid siege
orders after their normal payment attempt. If a single weapon can
be covered by the next minute's iron income and its wood is already
present, defer routine or offensive purchases that use iron.
Check again each step. This is conditional on an idle producer and
an unlocked weapon. A shortfall larger than that minute's receipts
releases the hold.

This rule only applies from Renaissance through Industrial on the
jobs-based land economy. It requires room for three units, at least
12 workers, at least 24 existing soldiers and no home alert or
current threat. It leaves labor, defense, the standing minimum and
payments in other resources alone. The normal age reserve still
applies. The [siege spending tests](../../tools/classic_ai/siege_purchase_tests.lua)
exercise these boundaries.

| Effect of protecting iron with gun infantry already selected | Paid siege | Armed departures | Guns firing | Confirmed hits | Towers destroyed | Gun last hits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First eight | 54 → 72 | 27 → 34 | 29 → 49 | 380 → 737 | 50 → 75 | 25 → 49 |
| Later ten | 89 → 111 | 34 → 43 | 26 → 40 | 163 → 487 | 32 → 53 | 11 → 36 |

These are totals over the whole common game. Hits need an identified
gun and a known fortification. A departure needs a typed march and an
issued roster that agree. The [factory study](CLASSIC_BATTERY_ORDERS.md)
describes the limits of linking a payment to a particular soldier.

## Economy, exchange and survival

Each cell shows the mean and median change per game in that order.
Lead excludes all wood from deposits. Raw exchange is the cost of
the opposing military losses less our military losses. Adjusted
exchange uses the [relative income measure](CLASSIC_EXCHANGE.md)
after discounting growth in unspent wood. A drop in civilian deaths
is good. The trials share starts, so do not add their effects.

| Comparison | Starts | Lead without wood | Raw exchange | Adjusted exchange | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| First narrow pilot | 4 | −4,913 / −3,891 | −4,028 / −3,478 | −5,068 / −3,983 | −2 / 0 |
| New line alone | 8 | +2,456 / +4,648 | −1,659 / −1,213 | −2,079 / −2,147 | −1.9 / −0.5 |
| Iron added | 8 | +6,196 / +7,870 | +3,798 / +4,748 | +4,709 / +4,228 | +0.4 / 0 |
| Both against original | 8 | +8,608 / +8,777 | +2,063 / +2,413 | +2,545 / +1,243 | −1.5 / −4 |
| New line alone | 10 | +861 / −45 | +322 / −340 | −133 / −333 | −7.1 / −8.5 |
| Iron added | 10 | +610 / 0 | −792 / 0 | −284 / 0 | −2.3 / 0 |
| Both against shipped roles | 10 | +1,424 / +2,372 | −430 / −505 | −456 / −188 | −9.4 / −11.5 |

On the later ten, the lead discounting only growth in unspent wood
improved by 721 mean and 1,454 median. Lead excluding all wood rose
on seven maps. Removing the largest gain still gives +374. The 10
controls ran to the cap. The combined pilot won one and ran to the
cap in nine. Most games were unfinished, so these panels support
the direct change to army composition and siege delivery. They
give little evidence about final win rate.

### Follow a bad outcome

On 3747 both versions reached Renaissance at minute 140. By minute
165 they had received 18,406 versus 18,387 iron and exactly 18,524
gold each. The new composition used much more iron. The request for
Imperial slipped from minute 147 to 165. At minute 180 it had 414
iron and 5,967 gold and was still in Renaissance. Its 21 soldiers
faced 86. The earlier version had reached Industrial and had 74
soldiers facing 24. This one map lost 20,077 in lead excluding wood.
Test gold-paid responses to observed opponents and protect the
resource that limits the next advance. A large positive stock of
gold says little about whether another soldier can be replaced.

## Fresh starts with both rules enabled

We replayed 16 consecutive seeds from 3800 to 3815 from Prehistoric
for up to 210 game minutes. Seat one ran on even seeds and seat two
on odd seeds. Seeds with remainder 0 or 3 modulo four used high
resources and the others used low. The opponent and control both
used Classic at `b847f514aa` (`currentmain`). The trial seat
(`powderline`) had the gun infantry and iron rules through
`ec91d51c01`. No change to riders or defensive artillery priority
was enabled. Both sides used the same PGO simulation.

[Training records](results/classic_gun_line_validation_payments.csv)
through the shorter game in each pair show 662 → 977 gun infantry
payments in the gunpowder epochs. Old infantry payments fell from
429 to zero, including 265 pikes and halberds. Nine of the 16
trial seats reached Renaissance. Over the full shared intervals,
[artillery records](results/classic_gun_line_validation_departures.csv)
show 159 → 169 guns paid for, 49 → 55 armed departures and 42 → 58
distinct guns hitting identified fortifications. Hits rose from
604 to 1,026 and total enemy towers destroyed from 81 to 102.

[Full game results](results/classic_gun_line_validation.csv) gave
each policy six wins, three losses and seven unfinished games. Lead
excluding wood rose by 3,148 per game on average, up on six maps,
unchanged on seven and down on three. Removing the largest gain
leaves +1,448. Counting wood consumed raised the mean difference
to +3,406. Raw military exchange improved by 1,128 and exchange
adjusted for the economies by 1,600. Civilian deaths rose by two
per game, with changes of −73 on 3800, +39 on 3807 and +51 on
3808. The median paired change on all these measures was zero.
These runs confirm the intended replacements and more siege fire.
They provide no evidence of a change in win rate.

## Reproduce

Use the [same prehistory starts and split PGO engine](CLASSIC_REPLACEMENT_ORDER.md).
Run Classic against Classic at the three-hour limit. The first
four late opportunities are 3649, 3686, 3695 and 3700. The next
four are 3707, 3710, 3713 and 3716. Use the same opposing seats
and resource presets as the [battery orders](CLASSIC_BATTERY_ORDERS.md).

Apply the [trial patches](../../tools/classic_ai/pilots/campaign/)
in order on the tested seat. Use `cleanqueue` as the control for
the eight and apply `gunfoot`, `gunstandard` and `gunmetal` in
sequence. For the later ten use `balancedpair` as the control.
Apply the same first two changes for `riflecore`, then the third
for `riflemetal`. The ten are the starts among 3740–3755 where
this control reached Renaissance before the cap. The final
`modernline` cleanup preserves emergency riders and prices
improvements using the replacement class for vacant slots.
The [rider pilots](CLASSIC_RIDER_ORDERS.md) in the last rows use
different opponents and answer a separate question.
