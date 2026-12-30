# Keep the quarry crew while a guard tower is waiting

At minute 100 in [Game 7](CLASSIC_GAME_7.md), Yellow had ten stone
and eight towers. Allowing more quarry jobs had previously moved
workers away from other resources. This test asks if an existing crew
can finish paying for a tower before leaving the quarry.

## Decision under test

On Standard land with the Prehistoric opening, check the pending
guard order and the actual stone cost at the spending forecast.
During Copper and Bronze, while stone is below the price of one
requested guard, leave up to one quarry's staffing limit alone
during routine redistribution. The limit applies to the entire
stone workforce. Six workers across three quarries already meet a
six-worker limit.

Keep hiring, target incomes, emergency moves, food, metal,
construction prices and the tower sites unchanged. Add no workers
to a quarry. The tests exercise a 148-stone tower, a crew of four,
an excess of two, a pending order that can be paid, no pending
order, islands and both age boundaries.

## Registration for 56301–56324

Use `be0fd3d5c1` on both sides of the mirror. Substitute
`6a8ab8a6a3` for each seat in turn. Both versions contain the new
tower reports, empty mine orders, the surplus wood limit and
recruit renewals. Play from Prehistoric for 300 minutes or until
game end. The selected pilot used an earlier version.

1. Match the first changed command to a quarry decision. If the
   change is the absence of a stop in the candidate, check both
   sides. A held assignment can still end for other reasons.
2. Compare the next five, ten and twenty minutes at equal time.
   Check stone deposited, the time to the first tower foundation,
   completion, updated mine coverage, lost workers and the food
   and metals foregone. Count time with a request but too little
   stone separately from an affordable request without a site.
3. Check the whole economy, first engagement after the change, raw
   and production-adjusted exchange. Report outcomes through 150,
   210 and 300 minutes. Keep unchanged seats. Average seat changes
   per map and show means, medians and sensitivity to removing the
   best or worst map. A local improvement can justify keeping a
   rule that does not settle the overall win rate.
