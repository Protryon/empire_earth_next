# Protect the last food before farms

The [quarry test](CLASSIC_QUARRY_STAFFING.md) had one player in
48 never reach Copper. On 56323 P1 the last two crews were
gathering berries. Stone had no boats. The army had fallen under
its target. The player had set aside food for two purposes, a
payment for Copper and some leeway to train workers and soldiers
while more food arrived. When the bushes ran out, the shortage
without a gatherer released the remaining food. The stock reached
1,050 before three citizens and a series of troops drew it down.
It fell to 20 and never recovered in time.

## Changes and development seats

On these four selected seats, start from Prehistoric with
`327899c62b` against `be0fd3d5c1` and substitute only the
first script. Use the same opponent on each map. The other
seats are 56301 P2, 56307 P1 and 56313 P1, which also
reached Copper late.

* `48e3334f8e` suspends extra borrowing while 12 or fewer workers gather
  food without boats. On 56323 P1, food reached 1,172. A thirteenth
  worker reopened the whole allowance. In the ten seconds after minute
  53 the town placed enough orders to bring food below 450. It still
  missed Copper.
* `88ed82d09a` closes just the unused food allowance at that point.
  It keeps the existing protections for hiring back to 32 residents,
  getting the first boats, training with other resources and paying
  for defense. The change affects the Stone opening when the next
  advance has been requested. The spending limit lives in the existing
  per-resource ledger.

## Broader opening check

Use the remaining 44 seats on 56301–56324, with no new draws,
through minute 100 or earlier finish. These are additional runs on
existing maps, separate from a new-map outcome test. Match each
seat to its quarry run. Verify identical commands up to the first
difference. Count failures to reach Copper, timing among pairs that
both advanced, worker count, farm workers, fishing boats, metal
deposits, spending, land deaths, army and Bronze at equal time.
Show mean and median changes and identify any opening that stalls
or loses its defenses. Count map pairs together, and report the
four development seats separately.

## What happened

The strict allowance changed one opening out of the four selected.
On 56323 P1 it reached Copper at 60:01. With 18 farmers and 53
citizens by minute 100, the town still had no army. A variant
that allowed a small defense (`b1f68409d7`) reached Copper at 60:31
and had 27 citizens and one farmer at minute 100. The original had
39 citizens and no farms. None of the three reached Bronze by then.

In 44 other seats, all 397,396 compared commands matched through
minute 100 and all 44 reached Bronze on both versions. Every
listed measure had a mean and median difference of zero. There was
no other example of exhausted food where we could test the response.

Keep the existing food rule. The failed opening had an earlier
cause. [Recovering the first fishing boat](CLASSIC_FIRST_BOAT.md)
let this town reach Bronze with workers and soldiers to spare.
The allowance remains a possible fallback for an inland town with
no launch site and no other source of food.

[The four selected openings](results/classic_pace_forage_selected.csv)
and [all remaining seats](results/classic_pace_forage_remaining.csv)
show the paired minute-100 observations. Epoch times are game
milliseconds. An empty time means the town had yet to reach the age.
The command count includes both players, counted once per pair.
