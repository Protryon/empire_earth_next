# What makes a raid on a metal mine worthwhile?

Denying production can pay even if the attacker never works the
mine. Measure how much gold and iron each town actually receives.
A fleeing crew can move to another patch. A destroyed tower can
belong to a mine the opponent has already abandoned. Either can
leave the enemy richer.

Both 16-map tests left the other side with more metal in total. Classic keeps its previous raid targets. The [larger party results](#independent-test-of-the-larger-party) separate the cost of recruiting siege from games where a party actually went out.

## Small tests

[161 saved-game comparisons](results/classic_metal_trials.csv) cover 45
variants on 17 positions. They share starts, and many try a single
idea on a map chosen because the previous version had trouble there.
The counts are useful for debugging. Treat different rows from the
same save as alternatives, not independent evidence. The
[reproduction notes](CLASSIC_METAL_TESTS.md) include exact scripts,
saved positions and seat assignments.

The last pilot, `pressure`, produced the following changes against
its own matching controls. A positive death count is a worse result
for the side named. Positive military exchange means the change
favored the attacker. All resource amounts are through the shared
sample in the corresponding pair.

| Seed | Own land workers lost | Enemy land workers lost | Own metal | Enemy metal | Military exchange | Net advantage |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 377 | 0 | +1 | −15 | −350 | +190 | +367 |
| 379 | −1 | +17 | +25 | −75 | −1,670 | +922 |
| 380 | 0 | −3 | −3 | +127 | +870 | +71 |
| 381 | 0 | −1 | 0 | −6 | −330 | −361 |
| 384 | +2 | +7 | −165 | −486 | +135 | +2,096 |
| 386 | 0 | +4 | +60 | −505 | +1,150 | +3,036 |
| 382, 385, 1627443 | 0 | 0 | 0 | 0 | 0 | 0 |
| **Nine windows** | **+1** | **+25** | **−98** | **−1,295** | **+345** | **+6,131** |

There were seven mine raids, three support orders, four tower
engagements, two confirmed tower losses, one temporary guard and no
worker dispatches. On 379 there was a Ram order but no mine raid,
so the downstream change cannot be credited to a direct attack on
a mine. Total collection changed by −159 for the attacker and
−3,545 for the enemy. Net advantage compares collection less listed
replacement cost of military units, workers and support on both
sides. It omits buildings, time lost, training queues and civilization
discounts. The table does not assign an economic value to retaining
a particular food supply or having enough troops on the spot.

### Find a mine worth attacking

* **Survey, Seek, Mark, Recon, Fresh and Camp.** Waiting for a
  visible busy crew at an unguarded patch found no opportunities
  in six Survey windows. Memory of worker visits is more useful.
  A nearby Settlement can persist long after workers leave. Mark
  cost 22 extra land citizens on 1627443 and lowered income by 2,694
  while the opponent gained 1,459. Fresh blocked mines with friendly
  workers and required new contacts. Even that change let the enemy
  deliver 1,056 more metal on 386.
* **Miners.** Steering individual soldiers toward workers near metal
  during fights reduced our metal by 696 and raised theirs by 245
  across four tests. The common combat targeting rules remain intact.
* **Hold, Anchor and their Camp variations.** Five soldiers could
  linger near the patch while the raid moved on. Anchor restrained
  the pursuit of fleeing workers. It improved net advantage by 1,972
  on 386. That did not justify posting guards on every patch that
  an ordinary raid passed. Onsite produced five holds in eight
  windows, 15 extra own land losses and 1,459 extra enemy metal.
* **Nearly vacant mines.** The separate [access check](results/classic_metal_access.csv)
  observed 28 assignment decisions on 370 and 23 on the High map.
  For each decision it compared the two metal crews to the current
  desired counts. On 370 each resource fell short once, even with an
  average 121 on wood. On High there were two shortages on gold
  and one on iron. A clear slot existed in each of those five cases.
  Desired counts themselves can be capped by available sites.
  This check alone cannot establish how much metal the town needs.

### When to attack a tower

1. **Breach, Single and Finish.** On 377 an epoch upgrade replaced
   tower 16777429 with 16777593 on the same tile. Single tracked
   the new ID but backed off repeatedly after losing support.
   Finish allowed the raid to finish a badly damaged tower. Both
   paid 2,240 more in military exchange than the control. Waiting
   for two breakers, or pushing on without protection, had little
   appeal there.
2. **Mass, Force, Rush, Fight and Strong.** On 376 a party of 31
   took the tower without siege. It cost 770 in military exchange
   for 210 less enemy metal. On 386 the first unsupported attack
   began with 36, reached the time limit with 19 nearby and left
   616 HP. The next party found the tower back at 1,500 HP and
   did take it. The exchange still fell by 900.
3. **Combat, Clear, Follow, Strike, Secure and Plan.** Protecting the
   siege changed the outcome on 377. Combat improved the exchange
   by 70. Strike also required recent worker sightings and improved
   it by 190. On 379 Combat killed a tower and the enemy lost 11
   more citizens, but its metal rose by 537. Other mines continued
   working. A tower alone is poor evidence of an active mine.
4. **Supply, Ram, Urge, Drill, Prep and Draft.** A standing order
   for equipment can compete with food production and advancement.
   On 376 only 35 wood was available for a 65-wood Sampson at the
   first opportunity. Prep checked for a free producer while the
   next raid was forming. On 386 it ordered one Sampson, later took
   the tower and reduced enemy metal by 393. Draft added the option
   of a ship already firing on the building. Supply saw ships near
   shore on 347, but the firing condition never occurred in a
   selected tower engagement. The ship cases have fixture coverage.
5. **Focus and Open.** Focus acted on first sight of the upgraded
   tower, before routine flight could cancel the approach. Open
   added exposed mines. On 386 that alone increased enemy metal
   by 1,206. A short guard mattered there.

### Can we mine it ourselves?

On 385, Claimcamp sent two workers toward gold patch 187 at
`(62,50)`, previously worked by the enemy. One started a Settlement
and worker 33554565 deposited 15 gold twice. There was no comparable
delivery after the expedition to patch 257. The log links deposits
to the worker's most recent accepted gather command. It records a
store, not the exact extraction site. In particular a first load
could already have been carried. The second delivery to the new
store is stronger evidence.

Claim, Claimcamp and Labor tried taking workers from existing jobs.
Labor, limited to a shorter walk, improved net advantage by just
43 relative to the same Nearby guard without the workers. Both lost
roughly 2,000 against the original position. Dig added the expedition
to Onsite. These tests give little reason to move a productive crew.

On 386 Station left five fighters for 25 seconds and released them
when two slingers came. Outpost tried to add safe staffing, but
mistook miners for guards. Contacts showed that ordinary miners
also have attack power. Watchpost ignored them. Pressure still
counts a citizen who is fighting. It reproduced Station's gain
on that map. A focused guard is temporary, and a safe opportunity
to gather can be rare. No successful takeover is assumed from a
`metal.hold` or `metal.work` message.

## Sixteen independent maps

[Both seats on maps 392–407](results/classic_metal_validation.csv) reversed the
pilot result. The opponent collected 51,518 more, including **5,871
more metal**. The change made 104 additional enemy land workers die,
yet failed its main economic test. This version (`cad371b29f`) is
rejected.

| Change from control | First seat | Second seat | Combined |
| --- | ---: | ---: | ---: |
| Own land workers lost | −109 | +100 | −9 |
| Own boats lost | −6 | +1 | −5 |
| Military units lost | +14 | −93 | −79 |
| Military exchange | +1,540 | −7,860 | −6,320 |
| Own buildings lost | +17 | −6 | +11 |
| Own collection | +741 | +880 | +1,621 |
| Own food | −8,979 | +2,838 | −6,141 |
| Own metal | −664 | −1,107 | −1,771 |
| Opponent collection | +67,944 | −16,426 | +51,518 |
| Opponent metal | +10,494 | −4,623 | +5,871 |
| Net advantage | −59,588 | +4,021 | −55,567 |
| Final army size | −29 | −13 | −42 |
| Final army strength | −232,627 | +603,849 | +371,222 |

The old and new scripts each recorded two wins, two losses and
28 time limits. Both reached Bronze in 29 positions, Dark in 28
and Middle in 19. Of those 29 Bronze times, two improved, three
slipped and the rest matched. The mean slip was 4.9 seconds.
Twenty-three of 32 comparisons had identical simulation ticks
through the end. All 122,043 pre-Copper tick comparisons matched.
The 16 controls and 32 challengers covered 493,600 simulation ticks.

Thirteen raids named a patch. Six targeted a tower and three
actually began a siege, all with ground support. Two of three
distinct targeted towers fell at some point in the shared window.
One fell within 33 simulated seconds of the first engagement on 403.
The timing of a later loss alone cannot tell us which party did it.
Three raids left a guard. None sent an idle miner.

### Why the party size matters

On 396 in the first seat, a party of 14 went for iron. Opposing
land losses rose by 99 but opposing collection rose by 39,036
including 6,915 extra metal. On 406 in the first seat a similar
detour preceded 76 extra losses at home and a drop in net advantage
of 59,858. This game also included a later attack on a guarded
mine. On 407 from the second seat, one open gold mine drew a party
of 14. Own losses rose by 118 and own collection fell by 9,745.
These are whole-game effects after a change of orders. They do
not count deaths directly caused by the detour.

Two other small diversions improved net advantage by 8,192 and
13,863 on 398 and 404. The 25-soldier party on 400 named a mine
but did not change the ticks. One siege recruitment on 395 without
a single mine attack accounted for 172 fewer land losses and
28,968 of the positive swing. A rule inferred from these particular
maps needs an independent test.

The follow-up (`e6510ba68f`) leaves small parties on the regular
route when a mine has no tower. The ordinary minimum is 16 with
two held at home. Allocate another five before committing to an
open mine so that at least 14 can keep raiding after detaching
the guard. The count at departure is 19. Losses in transit can
still shrink that group. Supported attacks on a single tower
keep their own requirements. The Lua test checks the boundary
with 18 and 19 departing soldiers.

## Independent test of the larger party

The [second 16 maps](results/classic_metal_holdout.csv) used fresh Prehistoric
starts, seeds 408–423 and the same two seats per map. All 119,941
pre-Copper comparisons matched, as did all ticks on 19 of the 32
pairs. The 48 games covered 496,204 simulation ticks. The control
won once, lost once and ran out of time in 30 games. The challenger
lost once with 31 time limits. Of 30 common Bronze times, four
improved, one slipped and 25 matched. The median change was zero.

| Change against control through the shared cutoff | Seat 1 | Seat 2 | Combined |
|---|---:|---:|---:|
| Land workers lost | +70 | −52 | +18 |
| Opposing land workers lost | +131 | −84 | +47 |
| Fishing boats lost | −9 | −1 | −10 |
| Military units lost | +126 | +63 | +189 |
| Military exchange | −3,710 | −8,415 | −12,125 |
| Buildings lost | −37 | +1 | −36 |
| Own collection | −40,112 | +9,245 | −30,867 |
| Own food | −929 | −11,832 | −12,761 |
| Own metal | −5,568 | +1,298 | −4,270 |
| Opponent collection | +15,445 | +32,725 | +48,170 |
| Opponent metal | +699 | +2,493 | +3,192 |
| Net advantage | −57,717 | −34,520 | −92,237 |
| Final army size | −86 | +36 | −50 |
| Final army strength | +162,481 | +316,503 | +478,984 |

Eleven of the 12 mine assignments targeted a guarded patch. Six
attacked a tower, all with ground siege. Four broke off. Two of
five distinct targets fell before the cutoff. One party left a
guard and none sent a miner. On 418 in seat two, Classic ordered
two Sampsons and sent 32 soldiers to gold. It broke off after
4.086 seconds of engagement with the tower at full health. The
control won at 4,764 seconds. The challenger played all 9,000.
The comparison of resources ends at 4,740 seconds for both.

In six pairs Classic ordered siege without launching a mine raid
before the shared cutoff. Together they accounted for −79,354
net advantage and +4,976 enemy metal. Seven pairs with actual
raids accounted for −12,883 net advantage and −1,784 opponent
metal at a cost of 3,317 own metal. This split is descriptive.
The decision to attack itself depends on what happened in the
game. It suggests testing prepared forces before financing
special siege. Keep the original target selection and army
production in play. Neither trial improved denial across the
whole field. The variants and their Lua fixture remain available
in the [replay instructions](CLASSIC_METAL_TESTS.md).
