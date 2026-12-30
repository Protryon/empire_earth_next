# Who worked the metal after the fight?

**Keep the ordinary attack selection.** In the eight duels below, explicitly
sending a formed army to the nearest known enemy metal store took fewer
deposits away from the opponent. The best takeover in the comparison came
from several raids and an ordinary army attacking the same defenses.

## Measuring a takeover

Run this on a Classic mirror or a duel between two versions of Classic.

```sh
python3 -I tools/classic_ai/mine_control.py game.log --players 1 2 --through-ms 18000000
```

The [reader](../../tools/classic_ai/mine_control.py) uses both sides'
`supply.mines` reports after the match. Each site matches on resource,
patch ID and coordinates. Players still make decisions from their own
information during the game.

* Establish a crew when at least three workers have orders there for
  90 seconds. Leave a contested start unresolved while both have crews.
* A new crew needs 90 seconds with at least three workers while the
  former user has at most one. Require both players' reports to span
  that window. Allow gaps of at most 45 seconds in a series sampled
  about twice per minute. The old crew's last qualifying observation
  must be within 20 minutes before the change starts.
* Count each handover once. A sustained recapture can count again.
  Record the last incumbent observation, the start of the new interval
  and the time of confirmation. A crew is a set of gather orders.
  Check deliveries separately to see what the mine produced.

This is a lower bound on visible changes of staffing. A distant mine
can be omitted from the eight recorded sites per resource. A missing
report cannot establish that a mine is empty. A human player has no
Classic supply report, so use this tool for AI duels. It cannot score
the human's own mines in Game 7.

## What changed with the Copper army?

The [paired seats](results/classic_pace_control_duels.csv) and
[site events](results/classic_pace_control_sites.csv) use the
[24-map Copper trial](CLASSIC_COLUMN_READINESS.md#copper-on-24-new-maps).
Each comparison stops at the earlier common sample. Seat 1 on 55218
has no metal reports. Leave the four staffing results for that map
blank and retain its game results. Across the 46 measurable seats
the following totals include revisits and count a mirror from both
perspectives when both comparison windows include an event.

| Policy | Took iron | Took gold | Lost iron | Lost gold | Net |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before Copper change | 21 | 20 | 22 | 20 | −1 |
| Copper army | 15 | 23 | 15 | 16 | +7 |

The strongest signal is fewer losses of established crews. Both
median changes were zero. Fourteen seats gained more sites, twelve
gained fewer. Fourteen lost fewer, ten lost more. No single feature
explains the difference. A tower can hold a deposit, a field army can
keep the opponent away and the opponent can also withdraw on its own.

## Aiming directly at a store

Start in Prehistoric on 55201–55208, odd seeds in seat 1 and even seeds
in seat 2. Compare with the same seat running the Copper policy, against
the unchanged earlier opponent in each case. Keep the game cap of 300
minutes and the earlier common sample for each pair. These are exploratory
replays of known maps. The three rows reuse those maps.

* **Course** (`course`) gives a Bronze through Industrial land army
  with at least two siege weapons and ten other soldiers a first
  destination. Pick the nearest stocked iron or gold mine in an active
  resource cluster with a reachable, remembered enemy settlement or
  town center within five tiles. Honor paused objectives.
* **Follow** (`follow`) also keeps that objective after a fight while
  advancing toward the same known building and free to attack.
* **Near** (`near`) limits Course to 40 tiles from town and a squared
  distance to home at most twice that to the known rival town. No
  command changed. A sighted town center can itself be an outpost.
  This filter tells us little about a genuinely contested boundary.

The [seat results](results/classic_pace_control_tests.csv) give each
pair's horizon, first changed command and full economic context.
Entries are mean / median paired changes. Positive exchange favors
the tested player. Metal is deposited iron plus gold. The adjusted
exchange uses production beyond stored wood. The two counts in
each takeover column show the reference and the test respectively.

| Policy | Changed | Took | Lost | Metal | Workers | Army | Citizen deaths | Used | Exchange | Adjusted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Course | 6/8 | 14 → 9 | 9 → 10 | −1,445 / −226 | −12 / −1 | −4 / −7.5 | +30 / +3 | +675 / +163 | −5,299 / 0 | −4,278 / +536 |
| Follow | 6/8 | 11 → 5 | 9 → 12 | −4,639 / −1,583 | −37 / −8.5 | −28 / −14.5 | +75 / +5 | −6,086 / 0 | −3,663 / −1,783 | −6,616 / −789 |
| Near | 0/8 | 14 → 14 | 9 → 9 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |

One win became a timeout with Course and a loss with Follow.
The other seven outcomes held. The outlier matters, but the
[first matched formations](results/classic_pace_control_rosters.csv)
also performed worse at the actual attack. Trace the same 153 departing
soldiers across six initial assignments for ten minutes, including
upgrades. They killed 37 citizens and toppled eight towers with the
ordinary orders, 21 and four with Course, 14 and four with Follow.
Losses were 106, 91 and 121. Raw exchange was −3,410, −3,600 and −3,840.

Of [22 Course orders](results/classic_pace_control_targets.csv), 19
marched to the named objective and eight rosters hit the named store.
Three stores fell within ten minutes to any friendly unit. With Follow
the counts were 25, 23, ten and seven. Repeated attempts can have the
same target. Destroying the store can still leave the enemy able to
rebuild while the attacking player has no crew within reach.

## Iron 271 on 55201

On Course, four marches toward iron 270 produced no hits on their
assigned stores. At minute 179.9, group 66 set out for town center
33562036 by iron 271 at (37, 45). Its 30 soldiers included two guns.
They hit that center 579 times, killed 18 citizens and destroyed
three towers in the first ten minutes. The center fell at 190.05.
The new crew was confirmed at 194.02, and orders for a settlement
and a tower followed. The new settlement received its first reported
delivery at 196.03.

With ordinary orders, raid 43 targeted a tower at (44, 44) at
145.79 and first hit it at 146.13. Raid 44 hit its replacement four
times. Group 40 marched toward (38, 45) at 152.49 and shared a
target with raid 45 at 153.16. The enemy store fell at 155.6 and
the tower at 155.9. The army landed 20 hits on the tower in the
ten-minute window from raid 45's departure. The raid landed two.
The new crew was confirmed at 159.52, **34.5 minutes earlier**.

## Does the second party get there in time?

The `fort.volley` trace records a target selection. Check `combat hit`
for damage credited to the departing soldiers. [Across 181 marches](results/classic_pace_control_overlap.csv),
32 had a new siege raid in the next ten minutes. In five marches the
groups selected the same fortification. All six such targets fell,
but [both groups hit only three](results/classic_pace_control_damage.csv).
Measure hits by original roster, including observed ID changes during
upgrades. Start with departure, stop counting the raid on its release,
and end the window ten minutes after the regular army marched or at
the common sample. Windows from consecutive marches can overlap.

Repeat the [eight seats with the most overlapping siege raids](results/classic_pace_control_rendezvous.csv)
with one change. If a Bronze through Industrial raid already has
artillery, try sending it to the destination of a land army with at
least twelve troops and a gun attacking the same opponent. Preserve
home checks, pauses, reachable terrain, independent retreats and
worker tower responses. Prefer a column already firing or advancing
through a breach. No extra soldiers are hired for this decision.

The test produced [ten orders](results/classic_pace_control_orders.csv)
in five seats. Four changed actual commands. Compare the first
[matching rosters](results/classic_pace_control_pairs.csv) in those
five games for ten minutes from the **raid's** departure. Both groups
selected three common targets with ordinary orders and one with
the change. They [both hit](results/classic_pace_control_impacts.csv)
two and zero, respectively. The two groups together killed 103
citizens and destroyed ten towers before the change, 105 and seven
after. They lost 123 versus 126 soldiers. Raw exchange moved from
+4,705 to +4,140.

On 55201 the original raiders first hit the replacement tower 180
seconds after leaving. With the shared destination the tower was
already gone at 149 seconds. Improving the army's own attack can
reduce shared fire. Judge the whole operation too. The tested seats
went from seven wins and one open game to six wins and two open.
Confirmed mine gains fell from 18 to 13 and losses from three to two.
Mean military exchange fell by 4,399, including a drop of 28,240
on 55203. The median change was zero. Keep the independent orders.
The stronger next test is to coordinate during assembly.
