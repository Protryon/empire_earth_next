# Three early purchases on 72 new maps

Keep all three rules. Bronze towns bought both tools sooner in 13
of the 16 starts where the new rule changed play. In the two direct
comparisons of marching units, upgraded soldiers and guns dealt
substantially more damage. Both formations still lost every one of
those troops. Protecting the guns after the escort falls deserves
a separate test.

These are three individual comparisons with their own immediate
predecessors. Each followed its linked plan, with 12 Low and 12 High
maps, random civilizations, paid research and the same PGO simulation.
For each seed run a mirror, then replace one side at a time. All 216
games completed without a simulation error or drift. A game still open
at minute 300 scores zero. Keep both seats together and count unchanged
games. Compare unit and resource totals at the last common sample.
Compare research commands through the earlier end of the two games.

| Purchase | Seeds | Changed seats | Won / lost / open | Maps ahead / tied / behind | Low W–L | High W–L |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| [Bronze tools](CLASSIC_BRONZE_TOOLS.md) | 61101–61124 | 16 / 48 | 21 / 20 / 7 | 3 / 19 / 2 | 13–9 | 8–11 |
| [Trebuchets](CLASSIC_TREBUCHETS.md) | 61201–61224 | 3 / 48 | 20 / 21 / 7 | 0 / 23 / 1 | 9–9 | 11–12 |
| [Pikemen](CLASSIC_PIKEMEN.md) | 61301–61324 | 6 / 48 | 22 / 22 / 4 | 0 / 24 / 0 | 11–11 | 11–11 |

No comparison establishes a win rate gain. With only one or two
changed seats on an individual map, the timing and combat records
explain more about the purchase than a small shift in final score.

## Bronze mining

Compare `c0416bb97a` with `eda2d57657`. All 16 affected towns
bought both tools and reached Dark in both runs. Measure the first
accepted research command for each upgrade. For the pair take the
later of the two commands. A negative number means earlier.

| Event | Mean seconds | Median seconds | Earlier / same / later |
| --- | ---: | ---: | ---: |
| Metal Working | −220 | −184 | 10 / 4 / 2 |
| Hardened Chisel | −117 | −131 | 10 / 4 / 2 |
| Both tools paid | −237 | −215 | 13 / 1 / 2 |
| Dark Age reached | 0 | −21 | 10 / 0 / 6 |

On the average of the 24 maps, omitting the strongest improvement
in metal takes the gain from +278 to −205. The advantage in total
use stays positive at +629 and so does the living army at +4.3.
One particularly influential game was 61113 seat one. From the
first change to the matched sample, that town lost 617 workers to
the enemy under the previous policy and 84 under the new one.
At the earlier defeat it was four epochs further along with 151
workers instead of one. The new game remained open. Across all
16 affected seats the median change in workers killed was **+5.5**.
The mean alone would give a misleading impression of protection.

## Trebuchets

Compare `42edf84a83` with `f706dba074`. Three towns spent their
gold earlier. In 61208 seat two the control never paid before the
paired endpoint. In 61216 and 61217 seat one, payment moved forward
by 708 and 1,052 seconds respectively. Renaissance arrived 28 and
40 seconds earlier. Neither side of the 61208 comparison reached it.
The three orders found eight convertible guns versus one at the
two later control payments.

Only 61216 sent these guns on a recorded Middle Age army march.
Four Catapults dealt 11,714 damage. Four Trebuchets dealt 22,265.
All four died in each game. The control won at 297.6 minutes and
the new game remained open at 300. This accounts for the only map
that moved against the rule. Direct military exchange at the common
sample improved by 5,215 even as deposits less stocks fell 17,584.
In 61217 seat one the enemy killed 85 workers in ten minutes after
the first change in the control and 28 in the repeat. The upgraded
guns have no recorded Middle Age army departure there. Do not credit
that difference to a better assault.

## Pikemen

Compare `eb72ba62aa` with `a47d995077`. On the four starts where
both sides paid, research came 1,039 seconds earlier on average
and 832 seconds earlier at the median. Two more orders occurred
only with the new policy. The accepted orders found 147 eligible
Phalanxes versus 26. Four starts reached Renaissance on both sides.
The median moved four seconds earlier, the mean 183 seconds later.
A delay of 829 seconds on 61318 seat one accounts for the difference.
Only the new policy reached Renaissance in 61308 seat two. Neither
reached it in 61307 seat one.

On 61314 seat two the 24 Phalanxes on the earlier policy dealt
4,267 damage. The 24 Pikemen on the new policy dealt 13,575.
Both groups lost all 24. On 61307 seat one the new policy sent
another 18 Pikemen who dealt only 360 damage before all died.
The 61316 seat one armies each reported four replacements already
assigned to groups. Under the new policy three of the four hit targets
for 6,432 damage in total. None hit targets in the earlier policy.
The records distinguish conversions within an existing group from
units that had already upgraded before departure.

## Economy and combat

Each entry is the mean paired change across all 24 maps in its
comparison. **Every map median in this table was zero.** The effect
tables contain the signs, intervals and results after omitting the
best and worst map separately for each measure. A positive death
count means more units lost. Use gold plus iron for metal and
deposits less stocks to approximate spending. Raw exchange values
enemy military losses less own losses at replacement prices. The
strategic adjustment uses the two economies after subtracting stocks.

| Purchase | Workers | Army | Land combat deaths | Metal | Stored wood | Deposits less stocks | Raw exchange | Adjusted exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Bronze tools | +0.7 | +6.3 | −2.0 | +278 | −411 | +1,244 | +86 | +95 |
| Trebuchets | −0.4 | 0.0 | −0.2 | +122 | +9 | −495 | +194 | +101 |
| Pikemen | +3.5 | −0.3 | −6.0 | +299 | +247 | +41 | +36 | −129 |

All 25 changed seats had ten minutes of follow-up. Count on-map
workers killed by the opponent from the first change. The short
window excludes wood entirely. The extended worker counts run to
the common sample, so a long war can dominate the sum.

| Purchase | Own deaths at 10 min | Enemy deaths at 10 min | Nonwood delivered, change | Raw exchange, change | Own deaths through sample | Enemy deaths through sample |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Bronze tools | 50 → 46 | 23 → 34 | +2,239 | +5,335 | 2,522 → 2,424 | 1,907 → 2,504 |
| Trebuchets | 145 → 66 | 23 → 41 | +1,535 | −395 | 511 → 499 | 347 → 442 |
| Pikemen | 70 → 67 | 167 → 198 | +1,161 | −4,385 | 942 → 656 | 430 → 453 |

## Records

Times are game milliseconds. `payment` lists affected seats only.
`n` describes workers or convertible units at payment. An empty
order means no accepted order before the earlier end. Match
`army.march` unit IDs from Middle through the start of Renaissance
and follow those units' hits against the opposing player to the
common end. `swap` lists typed `army.swap` events from Middle onward.
Unidentified party upgrades are outside this count. The replacement
and departure tables can overlap. A missing death only means the
trace has no death for that ID.

**Bronze tools**

[Games](results/classic_pace_gear_mining_games.csv) ·
[Scores](results/classic_pace_gear_mining_result.csv) ·
[Maps](results/classic_pace_gear_mining_maps.csv) ·
[Open games](results/classic_pace_gear_mining_open.csv) ·
[Effects](results/classic_pace_gear_mining_effect.csv) ·
[Seat changes](results/classic_pace_gear_mining_seats.csv) ·
[Samples](results/classic_pace_gear_mining_samples.csv) ·
[First differences](results/classic_pace_gear_mining_change.csv) ·
[Worker losses](results/classic_pace_gear_mining_workers.csv) ·
[Payments](results/classic_pace_gear_mining_payment.csv)

**Trebuchets**

[Games](results/classic_pace_gear_gun_games.csv) ·
[Scores](results/classic_pace_gear_gun_result.csv) ·
[Maps](results/classic_pace_gear_gun_maps.csv) ·
[Open games](results/classic_pace_gear_gun_open.csv) ·
[Effects](results/classic_pace_gear_gun_effect.csv) ·
[Seat changes](results/classic_pace_gear_gun_seats.csv) ·
[Samples](results/classic_pace_gear_gun_samples.csv) ·
[First differences](results/classic_pace_gear_gun_change.csv) ·
[Worker losses](results/classic_pace_gear_gun_workers.csv) ·
[Payments](results/classic_pace_gear_gun_payment.csv) ·
[Departures](results/classic_pace_gear_gun_march.csv)

**Pikemen**

[Games](results/classic_pace_gear_pike_games.csv) ·
[Scores](results/classic_pace_gear_pike_result.csv) ·
[Maps](results/classic_pace_gear_pike_maps.csv) ·
[Open games](results/classic_pace_gear_pike_open.csv) ·
[Effects](results/classic_pace_gear_pike_effect.csv) ·
[Seat changes](results/classic_pace_gear_pike_seats.csv) ·
[Samples](results/classic_pace_gear_pike_samples.csv) ·
[First differences](results/classic_pace_gear_pike_change.csv) ·
[Worker losses](results/classic_pace_gear_pike_workers.csv) ·
[Payments](results/classic_pace_gear_pike_payment.csv) ·
[Departures](results/classic_pace_gear_pike_march.csv) ·
[Replacements](results/classic_pace_gear_pike_swap.csv)
