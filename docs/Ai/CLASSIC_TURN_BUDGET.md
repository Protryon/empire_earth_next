# Keeping a Space Age turn within the instruction limit

On 60007 P1 at 225:48.788 the Classic step exceeded its allowance
of two million instructions. This happened in all three games of
the tower attack comparison, including the original mirror. The
player resumed issuing commands 5.130 seconds later and won the
mirror. Exclude all three results from the strategy test. Keep
the map for a separate rerun with the correction in both seats.

## What happened

The last pre-failure sample had 197 buildings, 180 citizens including
nine boats, and 92 military units. When the farms automated, the food
crew dropped from 64 to nine and the idle count climbed from 35 to 91.
The last stack frame was inside the farm census. Two costs coincided.

* Every ten seconds Classic checks whether a stationary worker needs
  help to leave a town blocked by trees, mines or other buildings.
  The old test looked up buildings for each distinct idle tile and,
  where a town was near, queried the map separately for each of four
  resource kinds. On the failing turn worker assignment used
  1,421,615 instructions. By the end of the economic pass the meter
  read 1,548,950.
* The building planner counted the whole player by class, then asked
  the engine to scan the whole player again for each building type.
  After the first count the meter already read 1,987,300.

## Changes

`3244a717c5` reuses the existing census and counts unfinished plots of
the active farm class separately. The census alone gave this player
enough room to finish the game at 250:10.781. The first 15,864
checksums and the first 20,184 commands and 904 samples agreed with
the original through the failing turn.

`5828e0a04d` bounds the rescue search. Only a completed own Town
Center or Capitol can form the town edge of the pocket. The search
can visit a tile three steps away and inspect its neighbor, so a
worker more than four tiles beyond the footprint cannot need this
rescue. Share those bounds for one step. Within them, read all
resources in the same radius once and keep only trees, iron, gold and
stone. The rescue still checks dry land, access to the tree or mine,
existing jobs, mine capacity and rally safety.

## Matched replay

Use the same [paid PGO runner](CLASSIC_RELEASE_CLAIMS.md) and the
`d590fc1589` mirror on the original High start. Compare simulation
checksums, both players' accepted and rejected commands, including their
resource balances, and both players' population samples. Ignore the extra
print statements. The counter reports the cumulative charge at each
marker, including instrumentation. It measures the Lua budget, not
elapsed time.

| Policy | Checks through trigger | End of economic pass | End of purchasing | Result |
| --- | ---: | ---: | ---: | --- |
| Trace original | 15,864 | 1,548,950 | exceeded limit | interrupted |
| Census only | 15,864 | | | completed game |
| Exit search enabled at the failed turn | 15,864 | 914,280 | 1,484,215 | completed turn |
| Exit search from start | 15,804 | 912,540 | 1,491,840 | completed turn |
| Both changes from start | 15,804 | | | completed game |
| Additional shared area cache | 15,804 | 855,630 | 1,433,440 | completed turn |

The first differing record when the narrower search runs throughout is
at 224:57.488, 51.300 seconds before the failure. An earlier command
changes the ensuing fight. Measure the saving with the search first
enabled at the failure itself. It saved 634,670 instructions through
the economic pass and left about 26% of the allowance at the end of
purchasing. The full corrected mirror finished at 252:39.551. P1 won.
The optional larger area cache required filtering each site back to
the original radius for a further 58,400 instructions on a different
state from the failure. Leave it out.

The [blocked hire tests](../../tools/classic_ai/cutter_exit_tests.lua)
cover the edge of the search, a Capitol, a mixed resource site, and
workers well away from a town. Also run the
[home](../../tools/classic_ai/home_tests.lua) and
[robotic farm](../../tools/classic_ai/robotic_farm_tests.lua) checks.
See [replay comparisons](results/classic_pace_budget_replays.csv)
and [instruction readings](results/classic_pace_budget_profile.csv).

## An island port search on 60409

On the Low start, P2 exceeded the same allowance at 123:07.145
and again 1.026 seconds later in all three games of the bow comparison.
Keep the failed games out of that comparison. Replay both policies
with the port fix on both sides.

At the first failure Classic considered a dock twice in one purchase
review. The 132 distinct eligible worker tiles were on two land masses.
The shortcut for a single island stopped working as soon as any worker
lived on a second island. The planner then compared every origin
with every inaccessible site.

In `f6fdc158a4` each distinct worker tile is grouped with an earlier
one when `ai.reach` says they share a nonzero land mass. Compare
against at most the first eight representatives. Unmatched origins
get a separate check. For each site test the representatives against
the dock and land around its footprint. Walk the original list in
order for the danger check. Two workers on the same island may have
very different routes. Reservations, the 48-site limit and the final
nearest builder selection are unchanged.

In the [two-island fixture](../../tools/classic_ai/shore_builder_tests.lua)
208 origins and 48 inaccessible sites took 10,201 reach calls before
and 324 after. On a second pass, only the last site is reachable and
only the second worker on the smaller island can safely approach it.
The test also covers a worker with no land connection.

On the original turn, the first dock review cost 739,825 instructions
including the temporary trace. Grouping cut that to 215,025. The old
second review hit the limit. With grouping both completed and purchasing
finished at 1,279,309. The clean replay agreed with the original through
minute 132 on all 9,281 checksums and 10,604 command and population
records, with no script errors. The baseline also matched through the
two interrupted callbacks, so this is evidence about reliability.
It does not establish any change in match strength.

See the [replays](results/classic_pace_islands_replays.csv),
[site readings](results/classic_pace_islands_sites.csv) and
[step readings](results/classic_pace_islands_profile.csv). The
limits in the replay table count records through the first failure.
The longer counts cover the shared replay duration.

### Full replays

The [three rematches](results/classic_pace_islands_complete.csv)
on 60409 completed without script errors. Use the original PGO
executable, Low start, a mirror and both seats. Compare
`caeb469a24` and `b9ffdc61ed` with their port-corrected versions
`f6fdc158a4` and `f937118f8f`. The original mirror and corrected
mirror agree through 10,635 checksums and 13,289 commands and
population samples. The first changed command is P2's foundation
at 151:17.993, a Tank Factory in place of an Airport. Matching the
immediate replay does not imply every subsequent decision is the same.
P2 won at 273:53.501 in all three corrected games. The originals
ended at 274:15.731 with two script interruptions apiece.

## A repeated advance on 60503

The training site comparison hit the same instruction limit with
2,547 outstanding research entries. See [the production check and
correction](CLASSIC_INTERRUPTED_ADVANCE.md#when-permission-reopens-during-research).
The isolated replay ran to minute 300 without a lost turn.

## Replaying the four interrupted maps

Repeat each affected mirror and both substitutions on the same
PGO simulator with both policies corrected. These are separate
diagnostics. Keep the original games and exclude each interrupted
map as a whole from the corresponding strength comparison.
In twelve games, the ten wins stayed with the same players and
both unfinished games stayed open. All 535 interrupted turns
disappeared. Timing and army size can still change substantially.

| Seed | Change applied to both scripts | Interrupted turns before | After | Timing |
| --- | --- | ---: | ---: | --- |
| 60313 | Building census, trapped worker scan and shared port checks | 6 | 0 | Seat one substitution ended 46 seconds earlier |
| 60409 | Shared port checks | 6 | 0 | All three ended 22 seconds earlier |
| 60503 | Paid advance check | 13 | 0 | No change to finish times |
| 60603 | Paid advance check | 510 | 0 | Mirror ended 34 minutes 49 seconds earlier |

The [comparisons](results/classic_pace_budget_maps_checks.csv)
also include three additional games on 60503 with only the
port change. Those matched all commands, samples and checks,
including the same 13 interruptions. The [corrected runs](results/classic_pace_budget_maps_results.csv)
on that map changed only the age logic against the original
policies. On 60313 the first command changed before the
instruction limit, so the earlier finish cannot be attributed
solely to the six recovered turns.

On 60603 a second issue of the already paid Middle Ages order
preceded 3,256 requests for Renaissance, 1,031 for Imperial and
78 for Industrial. Each age was paid for once. The corrected
mirror requested each of those three ages once. Renaissance
arrived at 137:08 instead of 182:22. The two games against the
other policy matched all commands and checks. The
[age receipts](results/classic_pace_budget_maps_bills.csv)
include every seat on 60503 and 60603. The causes and policy
are in [the advance study](CLASSIC_INTERRUPTED_ADVANCE.md#when-permission-reopens-during-research).

## Stop looking for training sites after the final probe

At 268:03.521 in the Low mirror on 60802, the second town exceeded
the two million instruction limit while looking for a building to
qualify for the next age. It had 203 buildings, 172 civilians
including three boats, and 68 troops at the preceding sample.

Training buildings share a limit of 16 site probes per turn.
A refused probe sets a flag. Even with the flag set, the AI was
still looking for drop sites near every active resource centre,
sorting the centres and checking sites one by one. Each of those
calls was guaranteed to return no position.

In `d60c414289` the trainer search returns when the flag is set,
including after a failure partway through the list. The final
allowed probe still gets its chance. The next step can search from
the start. Leave the other building searches alone. For example,
support buildings remember which centre to try next.

[Repeat the original mirror](results/classic_pace_spent_check.csv)
with only this change on both sides of `dec522ef8a`. The test uses
the same PGO build, opening and orders as the
[escort comparison](CLASSIC_ESCORT_PURCHASES.md). The first 18,829
checks and 35,242 events matched, including 34,168 commands and
1,074 town samples. The interruption count went from one to zero.
At 268:04.547 the corrected town trained a battleship. The first
changed checksum followed 114 milliseconds later. Both reached
minute 300 without a winner. Keep this recovery separate from
the strategy score.

The [production site tests](../../tools/classic_ai/production_site_tests.lua)
exercise the last legal placement, a search exhausting its probes,
another class in that same step and fresh capacity on the next.

## Verify both seats on the two affected siege maps

Replayed the mirror and both substitutions from the
[extra siege comparison](CLASSIC_ESCORT_PURCHASES.md) through minute
300 or game end. Apply one correction to both Classic copies per
map. The original policies were `dec522ef8a` and `e2f38e1c85`.
On 60802 use only the production probe limit (`fe766abfc5`,
`923c295725`). On 60815 use only the
[age request correction](CLASSIC_INTERRUPTED_ADVANCE.md)
(`9f65d7b798`, `638a7f74db`).

The [six pairs](results/classic_pace_fieldrepair_checks.csv)
have 1,306 interruptions before and zero after. Four unaffected
games match through every checksum and command, including both
wins by seat two. The other two games reached the limit both
times. The production change first diverged after its interruption,
as above. The age fix acted before the later instruction failure.
In the seat-two substitution on 60815 the opponent ordered age
seven 3,407 times with one payment. After correction it placed
one order, paid once and arrived 2,196.666 seconds earlier. For
age eight the [order and payment history](results/classic_pace_fieldrepair_ages.csv)
shows 1,623 orders reduced to one, still unpaid at the limit.
Do not score either original map or its repair as independent
evidence for buying siege.

## Blocked coastal crews on Low 60616

In both the previous mirror and the second replacement game, seat 2
ran out of instructions at 7,252,739 ms. The stack ended in a tower
check while counting land jobs. Earlier in the same turn, the militia
had already done more than a thousand route checks under ship fire.

Two probes on seat 2 counted calls by phase at that instant. The
withdrawal phase made 1,071 calls to `ai.reach`. After the change it
made 37, a 96.5% reduction in this particular decision. Both versions
made 52 calls to `ai.units`, ten to `ai.seen` and 88 to `ai.unit`.
These are [instrumented call counts](results/classic_pace_shore_calls.csv).
The probes themselves cost instructions. Use the clean replays below
to check behavior.

`07b7116d85` keeps a local set in `shore_watch`. Each exposed
woodcutter can be part of several overlapping crews near several
ships. For a given worker the home tile and the danger along that
trip are the same for all those crews. Once reachability or safety
rules out the trip, skip just that worker until the next review.
A reachable worker still gets the usual inland tree check. Keep the
first four suitable workers in order. An attempted move ends the
review even if only part of the group received the order. The set
never persists between turns. `shore_watch_tests.lua` covers two
overlapping threats, both kinds of refusal and a fresh attempt.

### Complete replays

Use the same Low start and seed as the
[raid contact test](CLASSIC_RAID_CONTACT.md). Apply only this fix
to `a464b0efb3` and `33198034a5`. All three games ended with
player one winning. Across the two interrupted runs the first failure
and all the counts below are identical. They describe the same
incident twice.

| Game | Interruptions | Identical checks | Identical commands | Identical samples | First differing command or sample |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous mirror | 1 → 0 | 8,507 | 14,860 | 484 | 7,258,895 ms |
| Changed seat 1 | 0 → 0 | 14,143 | 23,159 | 806 | None |
| Changed seat 2 | 1 → 0 | 8,507 | 14,860 | 484 | 7,258,895 ms |

The [replays](results/classic_pace_shore_games.csv) that recovered the
turn finished 2,560.725 seconds sooner. The clean control still ended
at exactly 12,077,276 ms. Exclude this map from the original Low
comparison and keep its repair separate. The recovery measures a
failure in the shared economy and defense code.

## Two additional interrupted maps

We kept the following corrections out of their original comparisons.
See the [eight complete reruns](results/classic_pace_interruptions_games.csv)
and [research histories](results/classic_pace_interruptions_ages.csv).

* **60319, home relief.** In the first switched seat the old policy
  issued the age 12 request 1,882 times and age 13 another 25 times.
  Only one payment for each was accepted. The turn failed twice.
  Repeating all three games with the
  [existing order fix](CLASSIC_INTERRUPTED_ADVANCE.md) on each policy
  cleared the errors. The two clean games matched throughout. The
  affected game stayed unfinished at minute 300. The new game issued
  one request for each age. Age 12 arrived 480 seconds later and the
  next request did not get paid. A training command changed at
  14,412,680 ms, before the repeated age orders or the failure at
  16,421,588 ms. This comparison cannot isolate the effect of the
  duplicate requests on the later economy.
* **61010, release comparison.** Apply the earlier Space Age building
  and worker search changes to `2b8e411853`. They are already in
  `3098eb7f38`. Leave the fixed opponent alone. The interrupted game
  matched 19,056 checks and 35,086 commands before the first error
  at 16,278,461 ms. The replay removed 19 errors. The earlier release
  won as player two in a game that previously timed out. Both games
  against the fixed opponent and the second switched seat reproduced
  exactly. The previous-policy mirror timed out both times but
  diverged at 13,513,391 ms. Two move commands for groups of 38 and
  one switched order across successive reviews. Group processing
  uses a soft 55% instruction threshold, so even changing the work
  done before the group review can affect scheduling. That is one
  possible explanation for the swap.

All 21 interruptions cleared. These repairs show why an unchanged
winner is insufficient to establish identical play and why the
[release comparison](CLASSIC_RELEASE_COLUMNS.md) keeps the map
outside the original sample.

## A second interruption in the bow comparison

On 60419 the original player one script ran out of instructions at
16,596,008 ms during the seat two substitution. The port change that
worked on [60409](#an-island-port-search-on-60409) reproduced the
same failure. It left all three games unchanged through minute 300.

Instead apply the [training site limit](#stop-looking-for-training-sites-after-the-final-probe)
alone to the original scripts. First patch only the previous player
(`8fbfe46873` on `b9ffdc61ed`). Then also patch the current player
(`d08293e923` on `caeb469a24`) and replay all three games. Both
runs of the interrupted game reproduced 19,483 state checks,
26,355 commands and 1,110 samples. Both finished without errors.
The first changed command or sample was 47.196 seconds after the
old interruption. The other two games reproduced completely with
both players patched. All three remained open at minute 300.

Keep [these seven replays](results/classic_pace_turn_training_60419.csv)
separate from the original bow comparison. The changed instruction
budget alone can change the order of subsequent commands.

## The long coast on 60920

In the first switched seat of the army recall comparison, the previous
policy exhausted its two million Lua instructions at 11,884,616 ms
while checking which builder could reach a port. There were 28 workers
on one land mass. A diagnostic replay reported 1,214,302 instructions
used by the turn at the first placeable site (33,36) and 1,997,682 by
the 41st (44,32). All 41 failed. These counts include observation.
That replay ends early and is excluded from the full comparisons.

The training site limit alone left the error in place. So did an early
rejection when all builders shared a danger. In `7df5557970`, after
considering a placeable shore, stop looking for a better one if the
**whole turn** has used over 78% of its budget. The 48-site limit
still applies. Keep any usable fallback. A turn that starts with fewer
commitments may search farther. This leaves room for other decisions
on this map. A single expensive check can still cross the threshold.

First apply the change to the affected script alone. Then apply it to
both scripts and repeat all three games. All four replays completed
without AI errors. With both updated, all 47,527 state checks,
78,173 commands and 2,710 samples matched the original games through
the end. Player two won all three before and after. Keep these
[seven diagnostics and replays](results/classic_pace_turn_coast_60920.csv)
separate from the interrupted map's original result. Tests cover the
exact threshold, one instruction over it, a usable narrow fallback
and the next turn's fresh search.

## Saving the fleet request on 61522

The miner assignment pilot hit another limit on the **other** player's
turn. At 14,749,721 ms the engine stopped P2 during a live ship class
lookup. The old policy was `a171b22889`. Replaying it with the shorter
coast search still hit the same limit. Keep this match out of the
original comparison.

An instrumented replay of the turn started the age eligibility scan
at 1,597,810 instructions. Listing age 13 technologies brought that to
1,820,910. After inspecting candidates and queuing a University and
Siege Factory, the fleet had a request with only 919 instructions
left. The counts include the diagnostic code.

Change `c104edb4ac` leaves that request open above 90% of the budget.
The next turn compares live cost, attack, speed and health, including
any intervening upgrades. This covers both the first search ship and
regular fleet reinforcements. It consumes neither the request interval
nor the patrol slot. Transports and carrier orders have their own
paths. Tests exercise the exact threshold, one instruction over,
a busy turn, fresh stats and one purchase covering both demands.

Replay `fleet0518` applies that guard to P2 on the original setup. It
finished minute 300 without a Lua error, with all 21,096 state checks,
37,729 commands and 1,202 samples matching the interrupted run.
That test checks recovery on this turn. It cannot guarantee identical
orders every time a ship purchase is deferred. Ending building
selection earlier instead (`less0517`) changed the following turn.

Filtering the late eligibility list before looking up live candidates
(`short0525`) also preserved this replay. That changes a wider set of
turns and needs its own checks on ordering and availability.

[Five replay checks](results/classic_pace_turn_fleet_61522.csv) ·
[Decisions and budget probes](results/classic_pace_turn_fleet_orders.csv)

## Age requirements on a crowded shore

In the [guard release](CLASSIC_RELEASE_GUARD.md#results-on-the-frozen-maps)
on 63232 P1, the search for two missing age requirements ran into
the two-million-instruction limit at 17,153,588 ms. The coast search
compares candidate tiles with existing docks. Those comparisons can
reject many sites without ever reaching a placement probe. The
placement counter alone could not bound that work.

Change `9ec4fc3cde` checks the turn's instruction share before
another eligible building search. Above 78% it uses the candidates
already found. If none fit it leaves a cursor just before the next
untested entry. The next call wraps through the list from there.
Inside the coast search, check before each block of eight sites
and stop above 82%, preserving any usable fallback. Tests include
the two limits, resumption and a shore too crowded to make a probe.

Repeat the original High game on the same simulator. Use
`82d0246caf` with only this change for P1 and `6c4e5e7d48`
for P2. Both runs reached 18,000,252 ms. The original logged one
budget error and the replay none. At the offending step the replay
recorded the deferred search with cursor 13028.

The first 20,125 simulation checks agreed through 17,184,612 ms,
including the random state and unit checksum. Ignore the separate
AI memory hash for this comparison. The first 60,054 commands and
samples in sequence matched. The repair order at 17,184,836 ms
broke the match, roughly 31 seconds **after** the interrupted step.
The repaired run had 63,947 commands against the original 64,073,
with 1,202 samples each. Keep it as a recovery check only. No result
on this map enters the release estimate.
