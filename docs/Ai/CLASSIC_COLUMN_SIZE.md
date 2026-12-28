# When a large request turns into a small attack

Classic selects a force, fills its open slots and waits at the
rally point. An ordinary land army can release its unfilled slots
after three minutes with at least twelve ready members, a clear
home radius and no fight. A [paid gun](CLASSIC_SECOND_BATTERY.md)
can buy it extra time. At the ten-minute deadline the remaining
orders expire even if the group is still small. Members can die
while gathering or defending, and the [first territory attack](CLASSIC_MARCH_ESCORTS.md)
can come much later. These are three separate counts.

## How much can the reserve supply?

The [observer](../../tools/classic_ai/pilots/campaign/rollcall.patch)
recorded [29 early releases](results/classic_release_reserves.csv)
after reaching Bronze on 3873, 3874, 3875, 3877, 3882 and 3883. It
reproduced 76,856 control tick records. Across the 29 decisions,
armies let go of 1,348 open slots. The medians were 16 ready and
46 missing. Eight uncommitted land fighters were available at
the median decision, five within 16 tiles of home. Four of those
nearby soldiers had at least half health and no attack in progress.
Across all decisions only two such soldiers matched open classes.
A soldier can appear at more than one decision.

Seven releases occurred during a home alarm. The release check
only covers a small radius. Dispatch can keep that army at home
after it stops requesting troops.

## Try planning for 36 land troops

[The trial](../../tools/classic_ai/pilots/campaign/attack36.patch)
keeps all held units and trims open land slots at evenly spaced
intervals, preserving the marks for [counter picks](CLASSIC_COUNTER_SLOTS.md).
Other domains keep their own slots. This happens just before
planning the battery for ordinary attacks from Bronze through
Industrial. A 36-member attack against a known fortification can
ask for six ranged guns, leaving 30 places for the rest. This does
not change standing force targets, payments or the ten-minute clock.

[Purchases and fortification hits](results/classic_column_guns.csv)
cover the whole common clock of each pair. Guns firing are distinct
gun IDs per game with a confirmed hit on an identified tower,
wall or gate. The number of guns in the issued rosters also counts
distinct IDs per game. They can include guns from previous orders.

| Starts | Guns paid | Departures with guns | Guns firing | Hits | Towers destroyed | Fortifications destroyed by guns |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| First four | 55 → 36 | 8 → 13 | 12 → 25 | 147 → 360 | 16 → 37 | 14 → 30 |
| Remaining twelve | 87 → 77 | 30 → 32 | 32 → 24 | 439 → 390 | 60 → 42 | 42 → 24 |
| All sixteen | 142 → 113 | 38 → 45 | 44 → 49 | 586 → 750 | 76 → 79 | 56 → 54 |

The [plan ledger](results/classic_column_plans.csv) gives a different
view. Keep Bronze through Industrial requests with at least eleven
minutes of observation left. Count each group once at its first march
and count a returning gun again if it joins a later group. Everyone
outside the battery is possible cover, including specialists.

| Measure | Current | 36 |
| --- | ---: | ---: |
| Plans | 64 | 67 |
| Median land plan | 64.5 | 36 |
| Open slots dropped at early release | 2,141 | 625 |
| Departures | 50 | 58 |
| With artillery | 36 | 42 |
| Guns without anyone else | 2 groups | 4 groups |
| With fewer than eight other members | 8 | 14 |
| With at least twelve other members | 17 | 17 |
| Median other members with a battery | 11 | 10 |

The [combat follow-up](results/classic_column_escorts.csv) tracks
all armed territory attacks with five or fifteen minutes left.
Across both policies the six gun-only groups lost eight of 14 guns
in five minutes. They destroyed eight buildings and killed no
workers. On 3884 group 28 left with two unescorted Catapults after
616.6 seconds. They survived and dealt 13,042 damage in the next
five minutes. A rule that abandons every incomplete attack would
also give up some of that pressure.

## Game outcomes

[Paired changes](results/classic_column_size.csv) show means then
medians. Positive civilian figures mean more lost. Adjusted exchange
uses relative economic strength excluding stored wood.

| Starts | Civilian deaths | Exchange | Adjusted | Lead less stored wood | Lead without wood |
| --- | ---: | ---: | ---: | ---: | ---: |
| First four | −54.8 / −47.5 | +5,878 / +2,993 | +11,288 / +5,298 | +30,354 / +17,148 | +34,111 / +22,417 |
| Remaining twelve | +0.1 / 0 | −4,213 / −418 | −5,456 / −544 | −10,438 / 0 | −10,142 / 0 |
| All sixteen | −13.6 / 0 | −1,690 / 0 | −1,270 / 0 | −240 / +1,624 | +921 / +1,153 |

Wins increased from five to six with six losses on both sides.
The lead without wood improved on nine maps, tied on three and fell
on four. Removing the best map leaves −5,054 per game. Gains on
3882 and losses on 3877 and 3878 dominate the mean. The reduction
in canceled orders is real. It did not yield more well-supported
batteries. Keep the existing size rule while testing reserve
transfers at departure.

## Reproduction

Use the [sixteen Prehistoric starts](CLASSIC_TABLE_STARTS.md)
with `aeb969a57e` as the tested control. The first four are
3875, 3874, 3882 and 3883. The remaining twelve complete 3872–3887.
Apply each trial patch separately to that version. Use
[attack_plans.py](../../tools/classic_ai/pilots/recovery/attack_plans.py)
and [battery_muster.py](../../tools/classic_ai/pilots/recovery/battery_muster.py)
on the common-clock results. For the follow-up, use
[the escort scorer](../../tools/classic_ai/pilots/recovery/siege_escorts.py)
on the tested seat's game log with the paired sample time as the
end. These overlapping groups are observations within a game.
