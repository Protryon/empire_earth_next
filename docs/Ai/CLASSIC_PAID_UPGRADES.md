# Computer players buy age upgrades

An ordinary advance now unlocks research. It no longer converts a
computer player's army, ships or defenses for free. The simulator used
to walk every kind-7 technology marked for the new epoch in
[the computer's epoch notification](../../crates/ee_sim/src/cp/player_game.rs).
That happened even with the cheat setting at `none`. Removing that walk
applies to all computer players. [Starting an advanced game](../../crates/ee_sim/src/tech/nodes/trees.rs)
still initializes the shared starting technologies for every seat.
Existing saves keep what the player has already researched.

A separate range improvement and the cost of building a tower were
already real purchases. So were the gathering and university technologies.
This change leaves the lobby difficulty options and the separate
`sees_all` and `fills_garrison` permissions alone. Use the restricted
seat when comparing the economy with a human.

## Spending order

[Classic purchasing](../../data/ai/classic_lua/purchasing.lua) checks
immediately upon entering an age and every five game seconds after
that. [Irrigation at the first granary](CLASSIC_FIRST_GRANARY.md)
now gets the first chance to spend. Classic then tries emergency
recruiting, one line order,
tower range and [research for active workers](CLASSIC_CREW_UPGRADES.md)
before regular production. Each acceptance updates the balance seen by
the next order.

1. Prefer the upgrade that converts guard towers and walls.
2. Prefer conversions of units already on the map, largest group first.
   Count the actual source classes in the [installed conversion effects](AI_LUA_UNITS.md).
3. Open lines for the standing army and outstanding requests, including
   prerequisite upgrades. A desired Pikeman can require the Phalanx
   upgrade even with no Spearmen left. Skip unrelated unused lines.

An unavailable producer, missing funds or a refusal never counts as
a purchase. Use the existing queue rules and price. When a completed
producer is available and income can cover the cost, protect the
price of one active upgrade. The usual limit is 90 game seconds in
peacetime. A tower upgrade that will improve existing defenses can
protect its stone through a home alert for up to eight minutes.
The budget expires even after failed retries. Existing towers and
fishing boats use the latest unlocked class until conversion finishes.

[Age of AI](../../data/ai/ageofai/research.lua) buys fielded conversions
in its second research tier. [Boom](../../data/ai/boom.lua) tries the
largest fielded conversion every 30 seconds. Both keep their
[separate tower research order](../../data/ai/lib/view.lua).

## Checks

* [The simulator regression](../../crates/ee_sim/tests/standalone_ai.rs)
  gives a computer zero stone and a 50-stone conversion. The computer
  advances and the upgrade stays available and unresearched. This
  assertion failed on the previous simulator at `d5bbd6960f`.
* [Lua tests](../../tools/classic_ai/line_upgrade_tests.lua) cover order
  priority, limits, attacks, missing and refusing producers, pending
  orders, prerequisites and the class in service before and after a
  conversion. [Receipt tests](../../tools/classic_ai/upgrade_orders_tests.py)
  reject wrong seats, stamps, technology names and repeated notices.
* In the Stone start on 52901, player one reached Copper at
  1,684,806 ms. At 1,685,034 the Town Center accepted research 3051.
  The balance fell from 50 stone to zero. The separate range improvement
  had already cost 175 stone. Citizen training continued while research
  was queued. The first observed converted guard tower retained range
  500. In Bronze the player ordered upgrades for defenses, 15 fishing
  boats and seven Spearmen within 31 seconds of entering the age.

## Reading a playtest

Run `python3 tools/classic_ai/upgrade_orders.py game.log --seat 2`
with an AI trace. The `line.paid` and `crew.paid` messages must follow
a successful research command on the same player, technology and game
millisecond. An empty units column means no line notice. Zero means
the strategy opened a requested line or prepared to rebuild a defense.
A receipt shows an accepted order. It cannot prove that a building
survived long enough to finish the research.

## Functional games

Use the optimized simulator with the installed data, Small Continental,
Standard High, Hard, Balanced, 600 population per player and `--cheats none`.
Use the same engine for the local computer and the opponent, 44 PT/s,
30-second samples, game log, AI trace and checksum trace. The six
Classic seeds each start in a different age. The two older engines
each play both of the last two starts.

| AI | Seed | Starting age | Limit in game minutes |
| --- | ---: | --- | ---: |
| Classic | 52902 | Prehistoric | 150 |
| Classic | 52901 | Stone | 120 |
| Classic | 52903 | Bronze | 180 |
| Classic | 52904 | Renaissance | 180 |
| Classic | 52905 | WWI | 140 |
| Classic | 52906 | Modern | 142 |
| Age of AI and Boom | 52907 | Stone | 120 |
| Age of AI and Boom | 52908 | Copper | 138 |

| AI | Advances | Accepted conversion orders | New tower tiers bought | Median wait to order |
| --- | ---: | ---: | ---: | ---: |
| Classic | 50 | 269 | 25 of 25 | 0.34 s |
| Age of AI | 6 | 15 | 4 of 4 | 1.36 s |
| Boom | 12 | 26 | 8 of 8 | 1.31 s |

All 310 [research receipts](results/classic_pace_paid_orders.csv)
were accepted. No player paid for the same conversion twice.
All 269 Classic line messages had matching research receipts.
Of these, 190 affected units on the map and 79 had no existing
units. The latter include planned orders. Test their eventual use
separately. The older AIs use their verb queues and have no Classic
line message. Each [age change](results/classic_pace_paid_advances.csv)
is measured from epoch entry, including ages with no new tower tier.

Classic bought 18 of 25 tower upgrades within five game seconds.
On 52903 player one's Middle Age order took 139 seconds, down from
749 with the short hold. On 52904 the Imperial order took 302
seconds, down from 659. An intermediate version released the stone
between two deposits when measured income briefly reached zero.
The corrected hold keeps its original deadline. These are targeted
checks. The games diverged after the spending changes.

The 52901 save test ran to 86 minutes with a checkpoint requested at
1,693,000 ms, after the first tower payment, before conversion.
Reloading at 1,693,167 ms matched all 4,067 remaining checksum
samples through 5,160,326 ms with no repeated payment. The simulator
used a fresh PGO profile with this research change. Two earlier
development runs on 52901 and 52902 produced identical checksums
before and after profile optimization.

## Comparison boundary

Use the paid simulator and scripts at `a42fb5d22b` or newer for both
seats and their control mirrors. Start from Prehistoric. A checkpoint
from the earlier simulator can include free upgrades and an old script
can omit the purchase entirely. Keep the previous results as historical
evidence. Repeat any strategy comparison on one ruleset, with a fixed
script overlay and executable and both seat assignments for confirmation.
The first 16 baseline maps under the final rule are 53101–53116.
The original 53001–53016 mirrors used the first paid policy, before
the longer stone hold.

## Direct improvements and comparisons

Use the simulator at `b7daed89b8` or newer for trials that change unit
improvements. A direct `ai.improve` call previously changed the balance
and the unit without a `next.cmd` receipt. That could make the first
different checksum precede the first visible order. Keep the original
common-prefix check and replay both sides with the same executable.

For example, on 53104 the first different order was a paid range
improvement for class 207 at 3,402,060 ms. The first different checksum
came 454 ms later. The [live turn test](../../crates/ee_sim/tests/standalone_ai.rs)
checks one refused improvement at 40 wood and a successful one at 33
wood, including the actual unit ID and selection hash.

Replaying eight mirror and eight changed games on 53101–53108, one
Stone start and two restricted three-player games reproduced all
164,551 checksum lines. The only changes to the game logs were the
222 accepted and 438 refused direct improvement receipts. A refusal
leaves the price unpaid. See the [receipt fields](AI_LUA_UNITS.md).

## Checking the price

Run `python3 tools/classic_ai/upgrade_orders.py game.log --seat 2 --improvements`
for direct improvements. This includes refused orders and orders
outside the priority rules. `source` labels a tower range or primary
army receipt when Classic also logged the reason. `quote` is the sum
of the advertised resources. `debit` compares the receipt balance to
that seat's preceding trace in the same millisecond. Leave it blank
when no such observation exists. A `cp spend` interval can confirm
a payment when it contains just one improvement.

The old Lua binding rounded the product of the listed cost and the
multipliers. The [payment account](../../crates/ee_sim/src/units/players/player/player_payment.rs)
prices the technology first and truncates the scaled amount before
applying the difficulty adjustment. On 53102 the tower range order
quoted 149 but took 148 stone. That could hold up an affordable order.
Use the same account for `ai.improve_cost` and payment. The purchase
rules and actual price stay the same.

The [fractional-price test](../../crates/ee_sim/tests/standalone_ai.rs)
uses seven wood times 1.125. The old quote failed the script's check
and the purchase never happened. With shared pricing the Lua quote
and charge are both seven. In two fresh optimized runs on 52903 and
52904, both discounted towers quoted and paid 148 stone and both
regular towers quoted and paid 175. All 8,872 checksum samples matched
the corresponding prefixes before the correction. Those seats already
had enough for the rounded quote.
