# Keep the escort alive and get through the opening

The [default orders and verification](CLASSIC_SIEGE_LIVE.md)
follow this pilot. They include the second wall, upgraded range
and a full match where the army kept changing its objective.

The [first drills](CLASSIC_ESCORT.md) showed that building ranged siege,
getting it to shoot, pulling infantry out of range and crossing the wall
are distinct problems. Here we break down two actual attacks and
run small paired tests of the resulting orders. All pilot scripts start
from `d0bfe824d1`. Keep the short list separate from fresh maps when
judging how often this will help.

## One spare Catapult and 21 requests

[Replay the planning decision](results/classic_salvo_one.csv) from
5,455,301 ms on 1780, seat one. A counter pick preferred the first
available unit. It could count the same Catapult again on the next pick
and fill most of a 32-slot order with requests for weapons. Simply
limiting the number of requests from 21 to 11 changed none of the
1,480 simulation checksums up to 6,720,701 ms.

| Order for group 26 | Guns requested | Guns in attack | First gun on attack | Party losses | Killed by towers | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 21 | 5 | 101:05 | 11/11 | 3 | −1,620 |
| Limit to 11 | 11 | 5 | 101:05 | 11/11 | 3 | −1,620 |
| Up to three | 3 | 3 | 101:05 | 9/9 | 2 | −975 |
| Count each free gun once | 2 | 1 | 94:40 | 12/12 | 4 | −865 |
| Same with `watchgap` orders | 2 | 1 | 94:40 | 6/12 | 0 | −360 |

Counting a spare once put the first gun on attack 385 seconds sooner.
It still died. An earlier launch by itself did little for its escort.
The last attack was ongoing at the cut. The group scorer follows unit
IDs on successive complete rosters until a change of task, dissolution
or the end of the replay. Only credit kills attributed to those IDs.
Exchange is the resource price of military units killed less that of
members lost. Buildings and worker deaths have their own columns.
Do not combine the loss totals of branches of the same battle.

## Same five Catapults

[Load later](results/classic_salvo_five.csv), at 6,050,381 ms, after
the army has committed to five weapons. The original repeated all 784
checksums. Compare the orders for the same launch.

| Orders | Party lost | Guns lost | Killed by towers | Towers taken | Enemy troops killed | Exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 11 | 5 | 3 | 0 | 4 | −1,620 |
| First firing position | 11 | 5 | 5 | 1 | 13 | −1,080 |
| Send help to the gun | 11 | 5 | 3 | 0 | 10 | −1,260 |
| Hold against a sortie (`prepgap`) | 5 | 4 | 0 | 4 | 10 | −660 |
| Return the close fight to the group (`charge`) | 11 | 5 | 6 | 1 | 18 | −320 |
| Recall the whole escort on target change (`rejoin`) | 4 | 2 | 3 | 3 | 21 | +885 |
| Also finish the move after losing sight (`watchgap`) | 4 | 2 | 3 | 3 | 21 | +885 |

The last party also destroyed two wall sections and a gate.
`prepgap` took one more tower and a Town Center. That matters even
though it is outside the exchange column. Aiming only for zero
tower kills can leave the artillery exposed to a counterattack.

## What if the gun can no longer see the tower?

Use [8,598,281 ms](results/classic_salvo_early.csv) and
[8,650,436 ms](results/classic_salvo_late.csv) of the same 1724 raid
in seat two. Follow Trebuchet 33563528 against tower 16784045 and wall
16784036. The unmodified `screengun` control repeats all 470 and 409
remaining checksums respectively. The weapon did no damage to either
object in either control.

With `rejoin` an infantry scout could pull back before the gun reached
its post. That hid the target. On the earlier save the gun dealt 1,800
damage to the tower and the tower survived. Towers killed six members
of the side. Preserve the gun's move briefly while it still has the
correct destination. It needs sight to fire again. Loss of vision
cannot count as a destroyed obstacle. From either position `watchgap`
took down both objects, left the gun alive and lost one unit to towers
by minute 150. Tower deaths in these two tables cover the seat, unlike
the group ledger above.

## Small tests from Prehistoric

Run Classic against Classic on Low resources, Continental. Use the
ordinary Copper draw and the last common sample up to minute 150.
The forward opponent uses `outerpost` and we switch seats. The
ordinary opponent uses `home` with passive logging checked separately.
Each row includes its unchanged games. The comparison is always
within a row. These are selected games in which to exercise the
behavior. One map occurs on both sides.

The first six experiments keep the [funded purchase](CLASSIC_SIEGE_PRODUCTION.md)
and its passive observer `fundview` on the reference side. Use 1713,
1724, 1777, 1780 for the ordinary opponent and 1716, 1724, 1778 against
forward towers. Lead is our delivery advantage after replacement costs.
Columns give the change in lead, the mean without the best map and
the total change in military exchange. Each map gets one vote per row.

| Change | Opponent | Mean | Median | Without best | Exchange |
| --- | --- | ---: | ---: | ---: | ---: |
| Count free guns once | Ordinary | −266 | 0 | −356 | +4,680 |
| Count free guns once | Forward | −14,805 | −14,162 | −22,208 | +3,780 |
| Up to three | Ordinary | −865 | −104 | −1,566 | +1,830 |
| Up to three | Forward | +3,883 | +1,586 | +1,451 | −910 |
| Engage after a tower sighting | Ordinary | −2,572 | −2,902 | −3,429 | +20 |
| Engage after a tower sighting | Forward | −3,495 | −276 | −5,147 | −2,700 |
| Hold against a sortie | Ordinary | −348 | −672 | −1,350 | +5,460 |
| Hold against a sortie | Forward | +4,346 | +1,135 | +52 | +9,910 |
| Return the close fight to the group | Ordinary | +2,786 | +2,743 | +1,002 | +9,260 |
| Return the close fight to the group | Forward | −3,623 | −1,031 | −6,002 | +6,565 |
| Recall and maintain the firing move | Ordinary | +10,921 | +3,291 | +2,003 | +11,130 |
| Recall and maintain the firing move | Forward | −430 | −1,031 | −1,224 | +7,940 |

With `watchgap` the exchange improved in six of seven games, +19,070
in total. We lost eight fewer citizens to combat and 12 more
buildings. Enemy losses increased by 246 citizens and 96 buildings.
The latter includes removals of unfinished sites and barriers.
Looking only at completed non-barrier buildings lost to us gives a
rise from 309 to 424, including 17 additional towers and 17 additional
town buildings. The gun ledger recorded 24 weapons and 13 losses
before, 19 weapons and 12 losses after. Guns themselves took down
three tower sites before and 25 after, including foundations.

The direction is much less certain for the economy. Map 1713
accounts for 37,675 of the 42,393 total gain and 161 additional
enemy citizen deaths. Average the two 1724 results together and the
six-map mean is +6,826, median +432 and mean excluding 1713 +656.
On 1780 the same side won earlier. The other six pairs timed out.
Neither the short list nor the two saved attacks estimate a win rate.

## Can the factory predict an attack?

Use the same four ordinary opponents and add 1714, 1720 and 1777 on
the forward side for the guarded-wall rule. It requires memory of
a guard tower within nine tiles of that owner's wall or gate. Test
the stricter spare budget (`guardgate`) and the funded budget
(`fundgate`). Then add the recall orders (`gatewatch`).
The last two rows use the broader funded wall trigger (`watchgap`)
on the original seven selected cases. Measure purchases and tactics
together against `home` or the passive `fortwatch` facing forward
towers. The trigger time is the earlier of an actual purchase and
a tactical intervention.

| Comparison | Opponent | Mean | Median | Without best | Exchange |
| --- | --- | ---: | ---: | ---: | ---: |
| Spare, guarded wall | Ordinary | −128 | 0 | −171 | −4,700 |
| Spare, guarded wall | Forward | +32 | 0 | −314 | −2,630 |
| Funded, guarded wall | Ordinary | +8 | 0 | 0 | −4,380 |
| Funded, guarded wall | Forward | +1,492 | −365 | −2,150 | −2,230 |
| Add recall to the funded guarded wall | Ordinary | −492 | −287 | −655 | −1,470 |
| Add recall to the funded guarded wall | Forward | +3,597 | 0 | +25 | +12,355 |
| Guarded wall and recall together | Ordinary | −484 | −271 | −645 | −5,850 |
| Guarded wall and recall together | Forward | +5,089 | −65 | +1,935 | +10,125 |
| Any wall and recall together | Ordinary | +4,854 | +3,361 | +1,375 | +4,200 |
| Any wall and recall together | Forward | +17,853 | +20,857 | +10,364 | +3,990 |

Do not subtract row means to reconstruct a tactical effect. The
common evaluation time changes when one side wins early. Check the
other funded starts before promoting a purchase rule. On 1780 three
unequal time limits across these tests continued to wins for the same side.

## Records

Use [the recipes](CLASSIC_ROLL_DEVELOPMENT.md#replaying-the-escort-and-its-orders).
In the tables below `front=1` identifies the forward opponent. The
first table uses `mix`, `cap`, `lead`, `prep`, `charge` and `watch`
in order. The second uses `gatePay`, `gateFund`, `gateShot`,
`allFort` and `allWatch`. Repeated rows for one game serve different
comparisons. `guns` and `targets` cover the arms with weapon telemetry.
A volley can change targets or restart before the building falls.

[Games](results/classic_salvo_games.csv) ·
[Totals](results/classic_salvo_totals.csv) ·
[Orders](results/classic_salvo_actions.csv) ·
[Purchases](results/classic_salvo_decisions.csv) ·
[Weapons](results/classic_salvo_guns.csv) ·
[Targets](results/classic_salvo_targets.csv) ·
[Buildings](results/classic_salvo_buildings.csv) ·
[Continuations](results/classic_salvo_extensions.csv)
