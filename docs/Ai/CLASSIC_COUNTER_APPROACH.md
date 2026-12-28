# Keeping Cuirassiers with the line

The [table choices](CLASSIC_COUNTER_SLOTS.md) put a few Cuirassiers
in the same attacks as gun infantry. A rider can outrun that fire
support. In the final open field trials, 312 attackers died before
dealing any damage of their own under the previous orders. Keeping
the two groups together reduced that to 213. Total attacking losses
fell from 10,892 to 9,831 across 720 pairs.

## Orders

In a Classic land attack or raid, [groups.lua](../../data/ai/lib/groups.lua)
looks for at least eight free Arquebusiers, Musketeers or Grenadiers
and three free melee Cuirassiers. With an armed soldier in sight the
riders wait by the center of the gun infantry. The infantry keep
shooting. All riders are released when an armed soldier gets within
six tiles of the line, within two tiles of a rider, or after eight
seconds. They have 30 seconds to press the charge before they can
be pulled back again. A failed move leaves them available to fight.

Ignore sea, air and crossing groups, batteries and linked escorts.
The first version pulled escorts away from their guns and cost ten
clears in the same 128 assaults. A special case also preserves the
volley when a separate order ties up enough riders to prevent a
charge. A missing aim on one of those riders cannot by itself make
the rest of the formation walk away from its shots.

## Paired encounters

Each pair reuses an initial position, composition, seat and opponent.
A clear is the scenario's combat objective. Each row reports the
change in military resources destroyed minus lost per pair. Field
encounters use 180 seconds, fortifications 300. See [all 6,480 game
records](results/classic_counter_approach.csv).

| Phase | Seeds | Pairs | Clears before → after | Mean / median exchange change |
| --- | --- | ---: | ---: | ---: |
| First, Imperial | 3820–23 | 96 | 57 → 70 | +441 / +160 |
| Broader Imperial | 3832–35 | 240 | 124 → 149 | +469 / +240 |
| Moving opponents | 3836–37 | 360 | 223 → 234 | +134 / 0 |
| Including escorts | 3840–43 | 128 | 103 → 93 | −122 / 0 |
| Protect escorts | 3840–43 | 128 | 103 → 103 | 0 / 0 |
| Protected, holding | 3846–49 | 720 | 413 → 462 | +327 / +160 |
| Protected, moving | 3850–53 | 720 | 452 → 472 | +131 / 0 |
| Final, escort checks | 3840–43 | 128 | 103 → 103 | 0 / 0 |
| Final, holding | 3890–91 | 360 | 206 → 225 | +306 / +160 |
| Final, moving | 3892–93 | 360 | 225 → 233 | +148 / 0 |

Against defenders holding position the final rule helped 225
exchanges and hurt 105. Against a moving enemy those counts were
170 and 107. With cavalry initially in front, clears rose from 100
to 115 against a position and from 106 to 115 in a meeting fight.
Starting in back gave smaller differences, 106 to 110 and 119 to
118. That last case averaged −5 resources. Repeated trials on
3840–43 are regression checks, not independent observations.

## From encounters to a whole game

The first [full starts](results/classic_counter_screen.csv) reused
the purchase pilots. The first approach triggered in two of four
spare gold games. Raw exchange rose by 366 per game while lead
excluding wood fell by 72. Protecting escorts triggered in one of
six games on the standard or spare gold policies. It changed only
one result for exchange, by +75. With the smaller cavalry reserve
it triggered in three of seven starts. Mean exchange rose by 493
while lead excluding wood fell by 599. Median changes were zero.
None changed a win or loss. The [matching event
windows](results/classic_counter_screen_events.csv) show how rare a
`counter.screen` was without a change to formation selection.

## Reproduce

Use the [tactical runner](../../tools/classic_ai/battles/run.py)
and frozen data from [line support](CLASSIC_LINE_SUPPORT.md).
Use [line_support.py](../../tools/classic_ai/battles/line_support.py)
with `--paired`, the seeds in the table, `--ages 6 7 8` and
`--meeting` for a moving enemy. The first two panels use age 7
alone. The first uses just the four and ten rider variants against
gun, mixed and spear. The broader set includes six riders too.
Run paired orders with `--trial-groups` and a frozen module for
the candidate. Use [imperial_escorts.py](../../tools/classic_ai/battles/imperial_escorts.py)
with eight draws, both values of `reverse` and the attacks with
Royal Cuirassiers for the fortification checks. Pair each Classic
order with the same case using `order="groups"`.

[Trail](../../tools/classic_ai/pilots/campaign/trailgold.patch)
and [field](../../tools/classic_ai/pilots/campaign/fieldriders.patch)
preserve the early trials. The initial field rule in `0e2fcd7094`
added a reset after broken contact, crossing protection and a check
for troops already moving. An interrupted comparison that read a
changing file was discarded and repeated on a frozen copy. Use
[charge_tests.lua](../../tools/classic_ai/charge_tests.lua) to verify
the actual orders, including other reservations, stale sightings,
a refused move and an attached Bombard.

The narrower reservation rule in `ded2f36498` reproduced all 1,696
final encounter records byte for byte, including replay fingerprints.
