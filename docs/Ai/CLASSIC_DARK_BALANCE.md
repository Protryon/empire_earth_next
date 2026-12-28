# Why did Classic stop in Bronze with food and iron to spare?

On the [Game 6 map](CLASSIC_GAME_6_REMATCH.md) Red spent 8,220 of
8,528 gold income on soldiers in one long Bronze game. It kept paying
for replacements while trying to collect 1,650 gold for Dark. This
case is `turnciv`, the experimental rule that checked the path
through the trees. On the control `newciv`, Red spent 2,100 of
3,315 gold income on soldiers before paying for Dark. Income and
spending here cover complete accounting periods while the advance
was pending. Starting stock also buys units.

## What the accounts show

Read the actual reserve from `classic_lua demand t2`. The cost in
these games is **3,168 food, 1,650 gold and 1,650 iron**. For example,
`newciv` paid at 7,883,558 ms, going from 3,314 food, 1,651 gold
and 1,774 iron to 146, one and 124. The unscaled database price
would flag the wrong towns.

The [41 full games and four Red runs](results/classic_dark_ledger.csv)
use the [woodline schedule](CLASSIC_WOODLINE.md#reproduce). Of the 41
duels, 34 requested Dark and 29 paid. In 20 starts at least one
sample showed only gold short. Four had at least twenty such
30-second samples. Count them across the whole saving period.
They need not be consecutive.

| Seed and tested seat | Only gold short, samples | With 24+ soldiers | Gold delivered | Spent on soldiers | Dark paid |
| --- | ---: | ---: | ---: | ---: | --- |
| 3925, 2 | 24 | 24 | 3,653 | 1,650 | Yes |
| 3928, 2 | 52 | 24 | 7,014 | 6,945 | No |
| 3931, 2 | 109 | 38 | 8,044 | 7,955 | No |
| 3936, 1 | 67 | 65 | 4,192 | 2,190 | Yes |

These four spent 18,740 of 22,903 gold income on military units.
The other 30 saving towns spent 31,880 of 73,883. This identifies
a problem to test. It does not say that skipping a particular
replacement is safe.

## Let the other resources pay for defense

Classic already considers [a better unit in the next
age](CLASSIC_REPLACEMENT_ORDER.md). That test looks at slots
one to three. Standing archers use a fourth slot. Even after
including archers the old test only waits if the advance is close,
within 30 seconds during a home alarm. A town spending nearly
every delivery can stay outside that window for an entire age.

Use the [saved starts](results/classic_dark_pilots.csv) to try
two approaches. The first extends the existing test. `bowcost`
uses the next generation of foot archers or gun infantry.
`bowpace` lowers the field requirement from 24 to 16 for that
slot and allows three minutes under attack. `metalcost` also
does that for Bronze riders. `bowcost` changed one of the four
original trials. `bowpace` and `metalcost` changed two each.
None brought Dark within those short runs. The same three policies reproduced all 5,006 remaining
ticks after a [Game 6 save](results/classic_dark_game6.csv) at
5,550,206 ms.

The second approach checks live balances. In Bronze, with Dark
ordered and fully reserved, protect gold from the standing cavalry
and archer orders if the other two resources are covered. Allow
orders that still leave the full gold payment. Never hold these
orders if gold income has stopped. Keep the existing orders for
citizens, infantry, artillery and immediate defense. Count paid
military queues in the field size. Require a separate number
of soldiers already present.

| Policy | Food and iron covered within | Field / already present | Land workers | Army | Civilian deaths | Deposits excluding wood |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Control | | | 513 | 87 | 195 | 123,521 |
| `mintnow` | In hand | 20 / 12 | 559 | 111 | 161 | 127,854 |
| `mintsoon` | Two minutes | 18 / 12 | 486 | 83 | 196 | 125,466 |
| `mintline` | One minute | 24 / 16 | 545 | 81 | 200 | 128,404 |

The totals use the four long shortages in the table above.
The first set of tests used the base price to choose starts, so
included 3945 and began earlier on 3936. Checking the actual bill
replaced 3945 with 3925 and moved the 3936 save forward. Keep
the earlier tests separate. The cleaned up version `mintfull`
checks that the pending payment is for the next age and matches
`mintnow` on 10,438 ticks plus four load records. No order changes before the first held purchase.

| Start | First hold ms | Control paid ms | Trial paid ms | Land workers | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| 3925 | 6,849,521 | 7,568,747 | 7,468,199 | 137 → 137 | 24 → 12 |
| 3928 | 6,463,745 | — | — | 95 → 136 | 128 → 111 |
| 3931 | 6,382,691 | — | 7,107,047 | 161 → 158 | 31 → 28 |
| 3936 | 5,556,248 | 7,442,036 | 6,800,786 | 120 → 128 | 12 → 10 |

A dash means no payment by that trial's end. A held order is a
decision. The actual training can change on a later tick. On
3925 and 3931 the first different order was 5,130 ms later.

## What happened in Game 6?

The second replay started at 7,050,731 ms, after Red had already
requested Dark. Compare the same section through 9,829.5 seconds.
Only `mintsoon` paid for Dark, at 9,253,268 ms. The control had
21 land workers and eight soldiers left. `mintnow` had 110 and 18,
`mintsoon` 111 and 19, and `mintline` 104 and ten. The control
lost 81 workers to Blue pikemen in three minutes. Blue sent a
different force in the other games. Do not credit the whole
difference to winning the same fight.

## Reproduce the short trials

Use the [same frozen opponents and PGO
runner](CLASSIC_WOODLINE.md#reproduce). Use the following inputs
to `local_duel.py` and `local_trial.py`. The patches are in
[the campaign directory](../../tools/classic_ai/pilots/campaign/).
Apply each independently to the control at `095941365e`.
The three-player continuations use the same purchase changes
over `groveturn`, with a leading `t` on the policy name. Blue's
scripts stay fixed and both other scripts change. Player two
is Red and three is Yellow.

| Seed | Seat | Requested ms | End seconds | Series |
| ---: | ---: | ---: | ---: | --- |
| 3928 | 2 | 5190000 | 7421 | Both |
| 3931 | 2 | 5560000 | 7451 | Both |
| 3936 | 1 | 4560000 | 6381 | First |
| 3945 | 2 | 6050000 | 8311 | First |
| 3925 | 2 | 6550000 | 8671 | Second |
| 3936 | 1 | 5310000 | 7991 | Second |

Use the recorded save stamp and stop one second before the
earliest end stamp for each pair. Compare only the candidate seat
and verify that only `purchasing.lua` changed. Count on-map
civilian combat deaths, resource credits by type and accepted
training commands. `dark` is the first sampled age of at least
four. `payment_ms` is the successful research command for
technology four. The two `wait` fields count the broader
upgrade checks as well as the new holds. The `bank` fields isolate
the new holds. Subtract boats from the citizen census.

[dark_funding.py](../../tools/classic_ai/pilots/recovery/dark_funding.py)
checks income and spending on complete periods inside the saving
window. It now recognizes the standing bow line and the limited
exception for a missing gun. A marker still needs its own accepted
training receipt. [dark_balance.py](../../tools/classic_ai/pilots/recovery/dark_balance.py)
takes the run directory, a new CSV path and the paired
`dispatch_panel.py` reports. It checks both games for a common
prefix before a hold and uses the common end sample.

## Full games from Prehistoric

Keep this rule in Classic. It affects the standing support orders
when paying for Dark and protects the payment only while there
are at least 20 soldiers including the queue, with at least 12
already on the map. The cost of an archer or rider can exceed the
new gold delivery. Compare the stock *after* the order with the bill.
The extra `classic_lua refill.bank` trace records the unit, army,
field size, gold balance, goal and income.

The [first 25](results/classic_dark_early.csv) and [later
16](results/classic_dark_late.csv) use the same seat assignments as
the ledger above. Follow the [first difference in
orders](results/classic_dark_early_windows.csv) or [the later
set](results/classic_dark_late_windows.csv) from the same game
time on both sides. Check the [earlier](results/classic_dark_early_cost.csv)
and [later](results/classic_dark_late_cost.csv) balances against a
common census. Stop at the last sample both games reached. Results
and end times use the full recording for each side.

Thirty-four of 41 towns requested Dark. **31 reached it, up
from 29.** Only four pairs changed orders, all four previously
identified long gold shortages. Three more held a possible
purchase without changing an order or a tick. The other 34
never used the new hold. That makes the additional starts useful
for checking for unintended effects. They provide no independent
examples of the rule improving a town.

| Seed | Time saved on payment | Workers | Army | Civilian deaths, change | Military exchange, change | Income-adjusted change | Net lead without wood, change |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 3925 | 101 seconds | 55 → 116 | 3 → 75 | −24 | +3,225 | +3,824 | +2,411 |
| 3928 | Reached Dark | 0 → 73 | 1 → 0 | −9 | −4,335 | +71 | +15,455 |
| 3931 | Reached Dark | 0 → 136 | 1 → 22 | −113 | +4,680 | +11,062 | +30,114 |
| 3936 | 641 seconds | 1 → 1 | 2 → 1 | +2 | +690 | +5,537 | +13,493 |

Across all 41 the mean changes were +6.6 workers, +2.2 soldiers,
−3.5 civilian deaths, +104 military exchange, +500 adjusted for
income with stored wood discounted, and +1,499 in net lead without
wood. Median change was zero throughout. On the four changed games
alone the mean and median gains in workers were 67.5 and 67. The
raw exchange gain averaged 1,065 with median 1,958. Omit 3931 and
the mean drops to −140. All four improved the adjusted exchange
and the net lead without wood. The closest case for the former
was 3928. Its army collapsed despite the stronger economy.

Both versions won eight, lost 15 and timed out in 18. The two
new Dark towns survived another 11 and 24½ game minutes, then
lost. On 3925 the control actually reached a higher age by the
end. Advancing sooner is useful even when further progress
depends on the next battle.

## Back on the playtest map

With the same [civilizations and fixed Blue
opponent](CLASSIC_GAME_6_REMATCH.md), the first hold in Red's game
was at 7,036,082 ms. In [the rematch](results/classic_game6_turns.csv)
called `bankciv`, Red paid at 7,627,058 ms, 256.5 seconds sooner.
It spent 1,620 of 2,880 gold income on soldiers while saving, down
from 2,100 of 3,315. Yellow did not use the new hold. Red had 63
land workers and 11 soldiers at 186 minutes. The original Red
had been eliminated. Yellow sent 22 raids and five town attacks
against Blue, compared with 25 and four before.

The same table includes the experimental [wood crew
rule](CLASSIC_WOODLINE.md) alone (`leafciv`) and together with the
gold hold (`jointciv`). The combined rule left Red in Bronze and
it was eliminated. Red still spent 7,890 gold on soldiers against
7,878 income while saving, through the last spending report at
11,096,990 ms. A weakened army can still consume the whole income.
These are three trajectories on a single map. Red and Yellow
change together. Blue's decisions respond to the other players.
