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
