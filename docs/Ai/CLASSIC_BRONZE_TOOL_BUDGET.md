# Pay for a mining tool on reaching Bronze

## Question and decision rule

Classic already [pays for Irrigation immediately](CLASSIC_FIRST_GRANARY.md)
and [prioritizes productive crews](CLASSIC_WORKING_TOOLS.md). On the
restricted Game 6 start the first metal upgrade still waited almost
22 minutes after Bronze. The town paid for the advance with one food
left. During the transition it continued spending income on other work.

Test reserving the live food and wood price of **one** mining upgrade
while that town is advancing. Compare `18d12ca742` to `fccc64186b`,
whose player is unchanged since `82de7bc218`. The earlier free unit
and tower conversions are absent on both sides. Keep the simulator,
permissions and opponent fixed. Neither the price nor the speed of
research changes. The normal queue still pays for each technology.

* Measure the number of switched seats with **both** Hardened Chisel
  and Metal Working accepted in the first two game minutes of Bronze.
  Include all seats, and report the subset with a full two minutes.
  Repeat at five minutes. Report the times of each payment, the first
  difference in orders, the number of plans, arrivals and missed orders.
  Check that the Copper Irrigation orders and charges remain intact.
* Check whether earlier payments produce more iron and gold by minutes
  90 and 120. A reserve can cost the town soldiers, fields or new workers
  at a vulnerable time. Check deaths, staffing, food, strength, the
  next advance and both measures of military exchange. Separate deposits,
  changes in stock and spending. Extra unspent timber earns no credit.
* Use the [release protocol](CLASSIC_ROLL_PROTOCOL.md). Freeze before
  opening 53701–53724. Play on Small Continental from Prehistoric under
  Standard rules, with random civilizations, 600 population per player,
  twelve Low and twelve High starts. Play a mirror of the previous
  release and switch each seat separately against the same opponent.
  Check the starting state, commands and available tick checksums
  before divergence. Keep stopped games in the comparison.
* Compare outcomes at 150, 210 and 300 minutes. Report open games
  separately. Average both seats within each map and show the mean,
  median, direction counts, weak quarter, interval and sensitivity to
  removing one map. A payment improvement can justify a narrow change
  when it survives the fresh tests without a material economic or
  defense cost. A claim about winning requires separate outcome evidence.

## What changes

[Purchasing](../../data/ai/classic_lua/purchasing.lua) acts only after
an accepted age order in the Standard land opening. Use the larger
eligible mining crew, with iron first on a tie. The crew must have six
or more workers, a completed producer and an outstanding technology in
the next age. The reserve lasts at most 90 game seconds. A home alert
suspends it. A lost producer or a crew below six releases it. Emergency
recruitment, worker recovery below twelve, Irrigation, line and tower
upgrades still have their existing priority. On arrival the usual
new-age research rules take over. The plan does not itself spend money.

[Regression cases](../../tools/classic_ai/crew_research_tests.lua)
cover rejected advances, missing producers, price selection, an exact
price boundary, crew losses, alerts, timeout and the handoff at Bronze.
Development maps 53101–53116, restricted three-player starts 52401–52408
and the [Game 6 replay](CLASSIC_GAME_6_REMATCH.md) stay separate.
