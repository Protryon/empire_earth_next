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

## Decision

Keep the crew in the default policy. The [pilot](results/classic_pace_quarry_pilot.csv)
changed two of four selected seats. One switched from a loss to the time
limit and one from the limit to a win. Its [first ten minutes](results/classic_pace_quarry_pilot_windows.csv)
gave little reason for confidence. Stone dropped from 675 to 407 and
two towers finished in each arm. We used new maps to check the mechanism.

On fresh maps, [all 20 first command differences](results/classic_pace_quarry_first.csv)
coincided with a decision to hold workers, across 15 maps. The other
28 seats had no command change. There were [238 such decisions](results/classic_pace_quarry_holds.csv)
in total. The first new tower order on the 20 affected seats came 52
seconds earlier on average and 32 earlier at the median. All 20 seats in
both arms finished a new tower within 40 minutes. First completion came
59 seconds earlier on average and 60 earlier at the median, with 13
earlier, two tied and five later. This counts any tower first ordered
after the change. It can be at a different site from the original request.

### Local checks

Totals from the first difference, previous / new. A report is one
strategy sample, about every 30 seconds. Short counts queued requests
below one tower price. Affordable means enough stone with a request still
queued. A missing site is one possible explanation. Bare counts sampled
iron or gold deposits with at least three workers at least ten tiles
from the origin and no armed cover. A pending tower still counts as bare.

| Minutes | Stone delivered | Short reports | Affordable reports | Orders | Finished | Bare / active, previous | Bare / active, new |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 5 | 2,287 / 2,703 | 145 / 128 | 5 / 8 | 10 / 14 | 6 / 7 | 446 / 841 | 443 / 840 |
| 10 | 5,747 / 6,342 | 253 / 230 | 13 / 12 | 27 / 32 | 19 / 23 | 833 / 1,723 | 802 / 1,699 |
| 20 | 15,634 / 16,138 | 407 / 370 | 27 / 24 | 69 / 77 | 58 / 64 | 1,357 / 3,640 | 1,335 / 3,629 |
| 40 | 42,425 / 42,903 | 606 / 511 | 191 / 194 | 144 / 147 | 136 / 142 | 1,844 / 7,436 | 1,782 / 7,433 |

The [same windows](results/classic_pace_quarry_windows.csv) show
the cost. At ten minutes metal fell by 888 while food rose by 561.
At twenty, metal was up 170 and food down 64. Deaths while mining
gold or iron went from 35 to 26. Deaths while quarrying rose from
30 to 35 and all land citizen combat deaths from 170 to 185. At
forty minutes those counts were 80 to 87, 40 to 50 and 426 to 484.
Earlier towers bought a small reduction in exposure. They did not
reliably keep workers alive.

For the [first outbound attack with a hit](results/classic_pace_quarry_contact.csv)
launched after the change, 18 previous and 19 new seats qualified.
The parties killed 36 versus 68 citizens, including 16 versus 28
working metal. Military value killed less lost went from −2,385 to
−1,855. These are selected encounters on diverging paths. Both the
attacks that never hit and home defense matter in the full results.

### Whole games

The [results at 150 / 210 / 300 minutes](results/classic_pace_quarry_outcomes.csv)
were 4–3–41 / 10–11–27 / 22–20–6 (wins, losses, open). Previous
mirrors ended 23–23–2. At 300 minutes three maps improved, one
worsened and twenty tied. The mean change in score was +0.042
and the median zero, with a sign test p of 0.625. The outcome is
unresolved.

| Matched metric | Mean change | Median | Omit best map | Omit worst map |
| --- | --- | --- | --- | --- |
| Workers | +6.2 | 0 | +2.9 | +8.4 |
| Army | −1.3 | 0 | −3.5 | +3.7 |
| Land citizen deaths | −8.2 | 0 | −3.5 | −10.4 |
| Food | +4,120 | 0 | +2,741 | +4,829 |
| Gold and iron | +1,845 | 0 | +1,102 | +2,236 |
| Deposits less stores | +4,396 | 0 | +2,611 | +5,369 |
| Raw military exchange | +1,184 | 0 | +492 | +1,600 |
| Exchange adjusted for production less stored wood | +2,119 | 0 | +804 | +2,561 |

Compare the [games](results/classic_pace_quarry_games.csv),
[matched seats](results/classic_pace_quarry_effects.csv),
[summary](results/classic_pace_quarry_summary.csv),
[losses](results/classic_pace_quarry_losses.csv) and
[attack parties](results/classic_pace_quarry_parties.csv).
These comparisons isolate the quarry change on the registered revision.
Subsequent mine siting and idle cover changes can affect its value.
