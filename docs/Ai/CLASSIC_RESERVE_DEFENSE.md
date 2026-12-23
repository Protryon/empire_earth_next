# When the town has no soldiers

On 511 Classic bought its last soldier at 120:15.803.
From minute 122 through 147:30, 52 consecutive observations
showed four or fewer armed land troops. The AI was trying
to advance and had at least 12 workers, 100 food and 50 of
at least one metal. On 47 of those observations a stronger
force was in the claim. At the end of the match zero troops
remained against 204.

The [spending experiment](CLASSIC_INCOME.md#limiting-the-extra-purchases)
showed the danger of letting the army keep spending
throughout an advance. Here the question is narrower.
If a defending army is almost gone, can a few immediate
purchases protect workers and buy time to recover?

## What the reserve blocked

The [observer](../../tools/classic_ai/pilots/recovery/bankwatch.patch)
checks pending land soldier requests in the normal production
pass from Bronze on. Require a stronger enemy inside the
claim, fewer than six land soldiers, at least 12 workers and
an advance in progress in the Lua planner. Check for an idle
producer, a currently affordable price and a full reserve
that would be drawn down by one soldier. Use the actual
production checks before spending anything.

The [replays](CLASSIC_RESERVE_TESTS.md#testing-four-defenders)
begin at minute 110 on 511, 90 on 514 and 126 on 517 and
530. The [observer and purchase counts](results/classic_workforce_emergency_orders.csv)
count one blocked step even if several different troops were
available. The observer matched every control tick. Only the
observer emits blocked-step records.

| Seed | Blocked steps | Of these, zero land soldiers | First blocked order with zero soldiers | Control and opponent |
| --- | ---: | ---: | ---: | --- |
| 511 | 1,498 | 1,379 | 125:20 | Current jobs vs earlier Classic |
| 514 | 834 | 834 | 96:01 | Current jobs vs earlier Classic |
| 517 | 606 | 573 | 126:00 | [Extra fields and nearby trees](CLASSIC_TREE_CREWS.md#opening-more-fields-when-a-ring-is-unsafe) vs earlier Classic |
| 530 | 238 | 200 | 138:06 | Current jobs in both seats |

These are selected positions with different starting
economies. The observations cover the shared time in each
pair. A blocked step is an opportunity. It does not predict
how many soldiers the town could sustain.

## The two purchase rules

Both changes run after normal training, only in the ordinary
job-based land economy. Count the armed land soldiers and
all military units currently training or queued. If the total
is below four, try a single pending soldier order. Require
room, an idle producer, a stronger enemy inside the claim,
at least 12 workers, a full reserve for an ordered advance,
and enough food left for one citizen. Verify a live troop
price and charge the pending request only on success. Stop
at four successful orders per age. The base policy still
handles all citizen requests.

* [Immediate defense](../../tools/classic_ai/pilots/recovery/lineguard.patch)
  (`lineguard`) can draw on the reserve while at least one
  resource still needs more than one measured income interval
  to reach the age price.
* [Income check](../../tools/classic_ai/pilots/recovery/syncguard.patch)
  (`syncguard`) also estimates when the last resource will
  reach its price. Skip a purchase that pushes a resource
  past that time at current rates. If a short resource has
  zero income, treat the wait as indefinite. Never put a
  resource with zero income into deficit or deepen its
  deficit. An estimate can change after the next raid.

## Four saved positions

Each entry shows **control / immediate defense / income
check**. The [matched positions](results/classic_workforce_emergency.csv)
and [worker history](results/classic_workforce_emergency_deaths.csv)
end at the last common sample. That is 132:30 on 514 and
150:00 on the other maps. Land losses include off-map
removals. Before delivery counts on-map deaths before the
first positive deposit, including deliveries before the save.
The half-minute reports count armed land troops. The army
column in the scores uses the broader military count. See
[worker orders](results/classic_workforce_emergency_labor.csv) and
[defense orders](results/classic_workforce_emergency_defense.csv).

| Seed | Checks with zero land soldiers | Land losses | Before delivery | Combat deaths within 12 tiles | Workers left | Army left |
| --- | --- | --- | --- | --- | --- | --- |
| 511 | 56 / 36 / 36 of 79 | 57 / 117 / 91 | 7 / 22 / 14 | 16 / 48 / 47 | 66 / 77 / 96 | 0 / 2 / 6 |
| 514 | 66 / 37 / 23 of 82 | 206 / 132 / 205 | 77 / 23 / 71 | 166 / 70 / 133 | 1 / 54 / 37 | 0 / 10 / 6 |
| 517 | 39 / 41 / 11 of 48 | 52 / 66 / 65 | 1 / 9 / 0 | 8 / 5 / 8 | 80 / 81 / 59 | 0 / 1 / 15 |
| 530 | 17 / 13 / 10 of 45 | 23 / 23 / 31 | 0 / 0 / 0 | 3 / 6 / 6 | 99 / 99 / 91 | 4 / 4 / 13 |

| Seed | Deliveries excluding wood | Soldiers lost | Buildings lost | Military exchange at cost |
| --- | --- | --- | --- | --- |
| 511 | 14,371 / 13,225 / 14,570 | 25 / 89 / 74 | 88 / 70 / 58 | +2,665 / −115 / +1,360 |
| 514 | 6,049 / 13,334 / 10,864 | 38 / 61 / 55 | 105 / 74 / 52 | +7,655 / +720 / +3,220 |
| 517 | 7,652 / 7,642 / 7,448 | 23 / 22 / 37 | 25 / 25 / 24 | +1,655 / +2,200 / +1,710 |
| 530 | 7,854 / 7,847 / 7,491 | 52 / 58 / 56 | 53 / 39 / 37 | +530 / +75 / −280 |

All eight tests spent four orders. On 514 both bought four
simple bowmen. The third order was 2.052 seconds later with
the income check. The control fell at 132:54.986. Both trials
survived to the cap. The difference between the two trials
shows how sensitive later losses can be to a small timing
change. Neither trial won.

On 517 the income check bought four Barbarians in place
of a Chariot Archer and three Persian Cavalry. It cut empty
army reports from 39 to 11. Combat deaths 13–24 tiles out
rose from 40 to 55. Crossbowmen killed 20 citizens there
whose last recorded job was wood, up from ten. Losses in
the inner twelve tiles held at eight. All 65 losses were
of workers with at least one delivery. That calls for
checking the safety of existing assignments as well as
getting replacements out of the training building.

## Three tests from Prehistoric

On 527, 531 and 535 the original test seat had fewer than
four land soldiers and a stronger enemy in the claim in
12, 39 and 42 reports from Bronze on with at least 12
workers. We selected these games for their long or repeated
shortages. Run each rule in seat two against job-based
Classic. All nine games timed out at 150 minutes. The
[receipts](results/classic_workforce_guard_purchases.csv) start at
Prehistoric, so the zero-army counts include the opening.
The first changed tick in all six tests came within a
second of the first new purchase.

The table shows changes against each control. Deliveries
exclude wood. A negative number in a loss column means
fewer casualties. Military exchange values the two sides'
combat losses by resource cost. The final column includes
deliveries on both sides and losses of workers and troops.

| Seed | Rule | Guards bought | Change in age | Land losses | Before delivery | Military losses | Buildings lost | Deliveries | Military exchange | Net advantage |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 527 | Immediate | 4 | Bronze to Dark | +3 | +5 | −2 | +18 | +981 | −140 | −586 |
| 527 | Income | 4 | Bronze to Dark | +19 | +5 | +11 | +24 | −507 | +135 | −3,794 |
| 531 | Immediate | 12 | Middle both | +58 | +1 | +43 | +3 | +256 | −480 | −9,774 |
| 531 | Income | 5 | Middle to Dark | −20 | −8 | +17 | −31 | −2,770 | −2,285 | −2,420 |
| 535 | Immediate | 4 | Bronze both | −5 | −15 | +2 | +15 | +531 | −590 | +799 |
| 535 | Income | 3 | Bronze both | −11 | −8 | −4 | −4 | −229 | +3,705 | +1,958 |

See the [immediate defense scores](results/classic_workforce_lineguard.csv)
and [hiring](results/classic_workforce_lineguard_labor.csv), and the
[income check scores](results/classic_workforce_syncguard.csv) and
[hiring](results/classic_workforce_syncguard_labor.csv). The
[commands](CLASSIC_RESERVE_TESTS.md#full-games-with-defenders)
keep every unchanged script identical.

Both tests reached Dark on 527 and lost more workers there.
On 531 the immediate rule spent four orders in each of
three ages. The income check prevented eight losses before
delivery but the town finished an age behind and with 22
fewer workers. On 535 the income rule improved military
exchange by 3,705 yet still ended with zero workers. A better
exchange alone cannot justify either rule.

## Losing the last soldier at home

The [narrower rule](../../tools/classic_ai/pilots/recovery/homeguard.patch)
starts the four emergency orders only with zero land soldiers
and no military training or queued. Before each order require
a visible armed enemy soldier within twelve tiles of town.
Keep the immediate rule's production checks and limit.
This tests whether the timing and location of the first
order matter.

In [the saved games](results/classic_workforce_homeguard.csv), 514,
517 and 530 matched every tick of immediate defense. The
first order on 511 came at 125:26.681 instead of 123:42.029.
It bought three simple bowmen and one Horseman. The town
lost 69 land workers, 12 more than the control and 48 fewer
than with the earlier intervention. Eight died before a
first load, compared with seven in the control and 22 with
the earlier orders. The town lost 23 fewer buildings than
the control and finished with three fewer workers. Its
army ended at one against 195. See [purchases](results/classic_workforce_homeguard_orders.csv),
[hiring](results/classic_workforce_homeguard_labor.csv),
[defense](results/classic_workforce_homeguard_defense.csv) and
[first deliveries](results/classic_workforce_homeguard_deaths.csv).

[Starting from Prehistoric](results/classic_workforce_homepre.csv),
the narrower rule left games 531 and 535 unchanged, including
the loss of the entire workforce on 535. On 527 Classic
reached Dark, lost 13 fewer land citizens, one more boat and
four fewer soldiers. The military exchange improved by 885
and nonwood deliveries by 739. It also lost 25 more buildings
and finished with six fewer military units. Half-minute
checks with no land soldiers rose from 104 to 106.
[Hiring](results/classic_workforce_homepre_labor.csv) followed the
same job rule. These games are small, selected tests. The
four purchases alone cannot explain all later differences.

### Does the change survive a full start?

Run 511 and 514 [from Prehistoric](results/classic_workforce_townstart.csv)
with the same opponent and save times. The [first purchases](results/classic_workforce_townstart_orders.csv)
came at 125:26.681 and 96:01.448. After loading those
saves, all 2,807 and 4,210 tick records respectively matched
the earlier trials that introduced the rule only at load
time. An independent [check on 530](CLASSIC_RESERVE_TESTS.md#updated-simulator-and-save-test)
also matched all 1,684 overlapping ticks of the uninterrupted
game with the trial on the prior build.

On 514 the control lost at 132:54 and the new defense
lasted to 150:00. By the shared cutoff at 132:30, land
losses fell from 256 to 182, and deaths before delivery
from 81 to 27. Classic lost nine more boats and 23 more
troops. The military exchange fell by 6,935. The gain
in deliveries excluding wood was 7,285. On 511, deaths
before delivery went from nine to ten and neither side
won. See [worker orders](results/classic_workforce_townstart_labor.csv).
These two games reproduce the save results. They do not
supply independent evidence from new starts on other maps.

## Sixteen new maps

We played both seats with the current job target, then
gave one seat the emergency purchases. Each game started
in Prehistoric. Alternate the test seat by seed, using
the [same initial settings](CLASSIC_RESERVE_TESTS.md#sixteen-new-games-and-three-seats-under-attack).
Thirteen pairs matched every tick. The three affected
games all ended at the 150-minute limit. The overall result
stayed at two wins, three losses and eleven timeouts.
Thirteen seats reached Bronze, eleven reached Dark and
ten reached Middle under either policy.

| Across 16 test seats | Current | Four defenders |
| --- | ---: | ---: |
| Land workers lost | 1,530 | 1,532 |
| Land combat deaths | 1,182 | 1,194 |
| Died on map before delivery | 251 | 357 |
| Boats lost | 194 | 181 |
| Army lost | 2,529 | 2,533 |
| Buildings lost | 766 | 748 |
| Workers left | 1,866 | 1,866 |
| Army left | 792 | 791 |
| Reports with zero land soldiers out of 4,384 | 1,246 | 1,258 |
| Food delivered | 622,279 | 623,505 |
| Other deliveries excluding wood | 428,515 | 428,877 |
| Wood delivered | 397,708 | 397,485 |
| Military exchange | +2,685 | +2,175 |
| Net advantage | +9,702 | +8,939 |

The [orders and losses](results/classic_workforce_finalguard_orders.csv)
show one group of four purchases per changed game.
On 539 the first order came at 144:04. The town lost
seven more land citizens, seven fewer boats and nine
fewer buildings. On 550 the orders started at 124:44.
Land losses fell by 44 and the town finished with 27
more workers and ten more military units. In both cases
deaths before delivery stayed level. The entire increase
of 106 came on 549.

The [paired scores](results/classic_workforce_finalguard.csv)
show the cost of averaging those towns together. On 549
the last report had two workers and three military units
against 34 and 14 before the change. Classic hired only
eight extra citizens overall. In [matched spending periods](results/classic_workforce_finalguard_spend.csv)
it spent 350 more on citizens and 790 less on troops.
The four short swordsmen were ordered by 112:40.259. The
largest wave of deaths came much later.

### The other side of three attacks

We chose the other seats on 542, 545 and 546 because they
spent long stretches under attack with no soldiers. Their
[results](results/classic_workforce_reverseguard.csv) are separate
from the 16-map totals.

| Seed | Land losses | Deaths before delivery | Army losses | Buildings lost | Nonwood deliveries | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 542 | −16 | −4 | −3 | −23 | +425 | +2,845 |
| 545 | −8 | +7 | −5 | −5 | +368 | −1,655 |
| 546 | −2 | +10 | +17 | +14 | +7,532 | +1,420 |

All three [bought four soldiers](results/classic_workforce_reverseguard_orders.csv).
They had 41 fewer observations without soldiers, lost
26 fewer land workers, ten more boats and nine more military
units. The towns ended with 268 workers combined, up from
133, after [113 extra hires](results/classic_workforce_reverseguard_spend.csv).
All three games ran to time. Extra production can be worth
the replacements, particularly on 546. These selected
results do not resolve the collapse on 549. Keep the
current reserve while investigating that failure.
The [recruit traces](CLASSIC_RECRUITS_UNDER_FIRE.md)
show what happened to each new group, when the fighting
reached them and how often they delivered a first load.
