# Counting specialists in a town attack

Two late attacks on the same map exposed a counting error. The
first order requested nine Howitzers, two Shermans and a Flamethrower.
The second requested eight Howitzers, three Shermans and four
Flamethrowers. Both passed the minimum for a town attack. Both
counted as **eleven** when Classic chose how much artillery to
bring. That skipped the entire [formation check](CLASSIC_BATTERY_ESCORTS.md).

The planner had reused eligibility for the default ground recruit.
Flamethrowers have a special role and cannot be that recruit. In
`ae2ed1df47` mobile armed land soldiers of the specialist and
anti-tank kinds count toward the formation. They keep their slots.
A gun can replace an ordinary troop as before. A surplus gun request
can become an escort. Nobody is taken away from an assembled force.
Medics, civilians and air defense retain their own rules.

## Two orders under the microscope

Replay 60709 P2 from Prehistoric, Low, against `b3e1a46c8b`, using
the [paid PGO settings](CLASSIC_RELEASE_COLUMNS.md). Both policies
are trials on `1a739fec0e` that reduce repeated air and sea requests.
One filters by class (`repeat1755`, `d4d461a19a`). The other keeps
one pending group per arm (`wave1745`, `85f6d4b809`). Neither support
policy ships with this correction.

The [two observations](results/classic_pace_specialists_trace.csv)
from `5be9b85c73` and `04028e189e` preserved all 28,106
[simulation checks](results/classic_pace_specialists_checks.csv)
and 39,547 commands and samples through minute 200. In the slot
lists the fields are class, quantity, AI kind, default recruit
eligibility, producibility and obsolescence. In both cases the
technology table allowed guns and the tank line offered an escort.

Hold each support policy fixed. Change only the count in `9b4773992a`
and `28fd96fc1d`, respectively. The [first changes](results/classic_pace_specialists_timing.csv)
were exactly at the measured orders. These are selected cases in
one seat. The changes below describe the mechanism, with no
independent estimate of win rate.

| Measure | Group 74, by class | Group 61, by arm |
| --- | ---: | ---: |
| Original guns requested | 9 of 12 | 8 of 15 |
| Original group when canceled | 10 of 12 needed | 8 of 12 needed |
| Revised guns requested | 2 of 12 | 3 of 15 |
| Time to march | 374.49 s | 178.52 s |
| Shermans, Flamethrowers, artillery at departure | 9, 1, 2 | 8, 4, 0 |
| Military deaths within ten minutes | 2 | 7 |
| Enemy workers killed | 11 | 5 |
| Towers, farms, other buildings destroyed | 1, 14, 16 | 0, 3, 10 |
| Enemy military losses less own, list prices | +535 | +290 |

See the [requests](results/classic_pace_specialists_orders.csv),
[muster](results/classic_pace_specialists_muster.csv),
[soldier IDs and conversions](results/classic_pace_specialists_soldiers.csv)
and [two, five and ten minute fights](results/classic_pace_specialists_fights.csv).
The existing weapon selector chose long-range Artillery for both
orders. The second force reached its departure threshold entirely
with tanks and infantry. Its three remaining slots were canceled.
The first force brought two guns, both fired and one was lost. The
two fights faced different resistance.

Before the change the next group in the by-arm run marched 1,096
seconds later. The by-class control had no further departures before
minute 222. At that shared cutoff all four games were open. The
[whole side](results/classic_pace_specialists_turns.csv) improved
military exchange by 2,195 with the first policy and lost 2,075
with the second. `minutes=300` denotes the final common sample.
The corrected runs continued to minute 235 or victory, so the later
finish in the timing table has a different observation window.
The default corrects the roster count. Whether to hold a later tank
attack for artillery requires separate evidence.

## Are repeated requests for support actually spending resources?

A request for a town attack can yield only air or naval groups. Land
troops are still available for a later review. This can produce many
more nominal slots than units the town ever buys. We tried two ways of
combining requests. **Neither is enabled.** Keep the specialist count
correction above independent of these trials.

* By arm, omit open slots for the same opponent and supporting arm
  while a previous town group still waits for that arm. Keep the
  available troops, the land part and other missions.
* By class, take only a pure support proposal with no troops assigned.
  Subtract overlapping slots of the same class on unfilled groups for
  that opponent, preserving the rest.

The first four by-arm pairs and three additional pairs use
`1a739fec0e` against `b3e1a46c8b` and the settings above. The four
by-class trials reuse the first four controls. The second set of four
by-arm pairs applied the same policy to `e2f38e1c85` against
`dec522ef8a`, with [funding for escorted guns](CLASSIC_ESCORT_PURCHASES.md).
All games start in Prehistoric. The first and by-class trials ran to
minute 222, the additional pairs to 265 and the funded pairs to 202,
or until the game ended. We chose examples with repeated proposals.
Many controls are clear victories already.

The table starts at the first omission and stops at the earlier
endpoint in each pair. The order columns count slots requested for town
attacks and actual successful training orders in units, respectively.
Purchases cover military units at the naval and air producers, including
other missions. They exclude transports, fishing boats and workers.
Exchange is the value of enemy military losses minus our own.

| Trial | Games | Support groups | Requested slots | Support units bought | Exchange at 10 minutes | Exchange through common end |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| By arm | 4 | 136 → 18 | 862 → 207 | 90 → 74 | 5,370 → 3,060 | 18,195 → 30,270 |
| Additional | 3 | 102 → 15 | 356 → 88 | 11 → 8 | 6,025 → 5,220 | 12,830 → 16,610 |
| Funded | 4 | 39 → 13 | 404 → 201 | 36 → 44 | 9,655 → 6,430 | 48,970 → 10,815 |
| By class | 4 | 181 → 63 | 1,066 → 194 | 54 → 32 | 4,500 → 1,640 | 11,255 → 12,425 |

A small number of purchases can be useful. In the funded games the
first ten minutes cost 35 troops in aggregate relative to the controls,
and the three wins took 604, 2,202 and 525 seconds longer. The fourth
game was unfinished. Part of the final exchange gap reflects opponents
still alive at the control's victory. The earlier measurements also give
little reason to remove the requests. Across the eleven distinct by-arm
games, **1,126 fewer slots** translated to only **11 fewer purchases**.
Tracking the paid units and their targets is more useful than a goal
of minimizing the request count.

### Checking the time limit and the roster correction

The first by-arm trial on 60709 P2 missed a victory by just 20.52
seconds at the minute-222 limit. Extending both arms to minute 235
reproduced every recorded command, sample and state check in the shorter
runs. The by-arm trial won at 13,340,966 ms with the old roster and
13,386,281 ms with the corrected one. Both by-class trials were still
unfinished. The correction alone on the original policy kept the same
winner on 60709 and 60711. It delayed victory on 60709 by 394 seconds
and matched 60711 through the end. These are outcomes of the counted
formations. Keep the count accurate while investigating what to do with
the last few empty places.

* [Campaign pairs and first differences](results/classic_pace_support_checks.csv)
  and [extensions with and without the correction](results/classic_pace_support_links.csv)
* [Group requests and actual purchases](results/classic_pace_support_requests.csv)
  and [individual support orders](results/classic_pace_support_orders.csv)
* [Matched towns](results/classic_pace_support_towns.csv) with both raw
  and economy-adjusted exchanges. The 300 row marks the common endpoint.
