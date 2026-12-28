# Comparing Classic strategies when changing one roll can change a game

Use this protocol when a patch changes a real decision but its game
score is hard to interpret. It follows the [single-map experiment](CLASSIC_RANDOM_DRAWS.md).
A replay checks reproducibility. A new offset tests sensitivity to later
choices. A new map tests generalization. Only the last adds another
independent map to the analysis.

## Before launching games

1. Write down the baseline, the behavior to change, the observable
   effect that would justify it and a plausible way it might harm the
   player. Choose the maps, seats, offsets, clock and comparisons now.
   Label any later changes exploratory. Leave a set of maps unopened
   until one candidate, including any combination of changes, is frozen.
2. Start both Classic seats in Prehistoric. Use a matched map, starting
   resources, civilizations, simulator, opponent, settings and seat.
   Vary only one player's policy. For experiments about Copper and
   later, check identical simulation ticks through the opening and the
   same Copper transition. Flag early differences. Test changes to the
   opening separately.
3. In each pair use the **same** number of extra draws on the candidate
   seat at its first Copper callback. Include zero. Retain both ordinary
   draws when overriding a favorite. Check the recorded values, script
   copies, clock and seed, and compare with an ordinary replay. A policy
   that takes no different action should reproduce the control unless it
   explicitly changes internal state or call order. Investigate exceptions.
4. Choose the exposure before looking at the result. Include quiet games
   in the overall comparison. Count how often the trigger fired and how
   often a command actually changed. A victory after a rare event says
   little about the event if its first observable effect did not improve.

### Hold the opponent civilization constant

Two games with the same seed can start with different opponents.
Player one can place an order before player two chooses a civilization.
On 49201 (Hard, Small Planets Earth, Standard Low, Space) both versions
started with Japan in seat one and requested a citizen at 56 ms. A test
policy also started a granary and sent a builder at 56 ms. Seat two
started at 568 ms with Russia in that game and France in the mirror.
Both versions reproduced their respective orders and checksums.
A repeat can reproduce a mismatch perfectly.

For two-player opening changes, use `--match-opponent-civ` with
[coverage_check.py](../../tools/classic_ai/coverage_check.py). It runs
the ordinary predecessor mirror first and supplies the resulting
premade civilization to seat two for both candidate runs. The
[simulator](../../crates/ee_sim/src/cp/player_game.rs) still makes
its normal random draw. Continue to compare the recorded civilizations,
upgrades, starting samples, checks and orders. In a local duel use
`--opponent-civ` with the premade **file stem**. Of the 23 stock
files checked, only `Classical Greece` needs a translation beyond
spaces and case. The log calls it `Ancient_Greece`.

On the two-minute replay the fixed comparison kept France with
identical upgrades. Naming France in a second control with unchanged
scripts preserved all 141 checks and 46 command receipts. In the
[initial](CLASSIC_RELEASE_2026_12_28.md) and
[follow-up](CLASSIC_RELEASE_COVERAGE.md) release comparisons, checking
the civilization records again across all 320 games found no mismatch
on any of the 64 maps, including the interrupted games.

This handles a difference in the opponent's starting bonuses. A real
order may still shift later draws. Keep both seats, fresh maps and the
existing sensitivity checks.

## What to measure

* **Direct effect.** Measure what the rule can plausibly change first.
  For surveys, track time to three fully staffed iron sites, gold staffing
  and actual deposits. For unit preference, count accepted training,
  refusals and Bronze delay. For defense, trace dispatches, damage to
  workers, deaths and enemy losses around the first decision. Follow
  repair crews through their trips and check the building too.
* **Tactics.** Use raw `military_exchange` for local decisions about
  targeting, formation, escort, retreat and siege. Compare enemy
  military list cost destroyed with friendly military list cost lost
  over that engagement. Keep the direct objective in view.
* **Strategy.** For the player's ability to sustain a campaign, lead
  with [relative military exchange](CLASSIC_EXCHANGE.md), then check
  each side's actual deposits, absolute losses and remaining forces.
  Report `deposit_net_advantage` separately. It subtracts list prices
  of fallen workers, soldiers and support units from each side's
  deliveries, then compares the two balances. Track citizen combat
  deaths, army strength, workers, buildings and age separately.
  A better trade can conceal an exposed economy. Lost buildings and
  future income are outside these price calculations.
* **Consistency.** Report the change in the average score and the
  change in the weakest score on each map. Take the minimum separately
  for each policy on the same fixed set of offsets. Also compare the
  worst citizen toll, the weakest army, positive and negative pairs,
  maps with reversals, and results with one map removed. Selecting
  only rolls where the original lost invites regression to the mean.
  Selecting the best variant after each game gives a hindsight ceiling
  that an AI cannot implement.
* **Outcomes.** Use the last simultaneous sample before the earliest
  finish in each comparison on a map. Count actual victories and
  defeats through the full budget separately. A time limit is unresolved.
  Record missed ages separately from time to advance. When a candidate
  changes a win or loss to a timeout, extend the unfinished side to
  300 minutes and verify every earlier tick and gameplay event. Check
  the worst collapses even when the mean improves.

## Inference and shipping

### Resolve the engagement before judging the game

For a local tactic, the first matched fight is the primary test.
Define the objective and the time needed to act before comparing
outcomes. In an artillery defense, count damage by the same guns,
completed buildings lost, workers hit or killed, military losses
by price on both sides and how many defenders remain. A retreating
gun can spare the settlement without dying. Follow it for long
enough to distinguish a retreat from an immediate second salvo.
Record who paid for replacements and when the next age was funded.

Keep the whole-game result beside this comparison. Random draws,
new destinations and other decisions can diverge after the first
changed order. A later defeat alone does not undo a repeatable
local gain. Trace suspected downstream harm to an action, for
example spending the last iron for an advance or stripping the
home garrison. Measure it again on matched starts. Preserve the
better tactic when a separate failure needs its own fix.

Report inactive cases too. If the army never had a second rider,
that game tests whether the strategy supplies a detachment. A
test with the riders already present answers how to use them.
When fixing a count, retain the accurate count. Reproduce any
useful behavior of the old policy as an explicit tactical or
production choice and compare it against the corrected baseline.

### Check when a defender got the order

A worker defense can run on a hit (`p1 -`) or during the strategy
update (`p1 next`). In `tower_orders.py --decision screen`, the
[replay checker](../../tools/classic_ai/pilots/recovery/decision_rolls.py)
uses the unmodified control to select the callback. It requires
one `militia.screen` or `militia fight` receipt for the same seat
and millisecond. A subsequent `militia.hold` report describes the
same alarm. Counting it as a second decision would reject valid
replays.

For example, on 2869 at 4,711,850 ms, seat one issued the attack
during the strategy update. On 2852 at 5,069,411 ms, seat two
responded on a hit. Keep the exact callback when checking the draw
receipt, the preceding history and the first command that changed.
Use `--histories` to flag duplicate continuations even when the
draws themselves differ.

### Summarize the variation

Show the average gain with equal weight per map, the median
of map averages, the median across matched pairs and the median
when a command changed before the common cutoff. Keep all
pairs in the primary estimate. The conditional median describes
the cases where a policy acted. Test what happens when each
pair and each map is omitted in turn. Keep both good and bad
outliers in the record. The [influence audit](CLASSIC_ROLL_INFLUENCE.md)
uses [this tool](../../tools/classic_ai/pilots/recovery/copper_influence.py)
for both single-seat and mirrored tables with multiple draws.

The [confirmation tool](../../tools/classic_ai/pilots/recovery/copper_confirm.py)
writes `influence.csv` alongside `spread.csv` when joining
verified mirrored games. Both use the same matched cutoffs,
seats and verified extensions. For the conditional median,
use the first changed command before the common cutoff even
when reporting the eventual winner. For metals, add gold
and iron in each game before taking differences or choosing
the lowest roll. For a loss count the highest roll is the
worst one.

Pair by map, seat and offset. Compute candidate minus baseline, then
average the offsets within a map. If a map uses both seats, average the
seats too. Give maps equal weight. Resample whole maps with replacement
10,000 times for descriptive 95% intervals. Show how much the conclusion
changes using only offset zero, and how often choosing another offset
reverses it. Resampling a few maps cannot establish a win rate.
Report exact counts with the intervals. Do not pool a targeted replay,
search set and final test as independent evidence of a selected policy.

* **Screen cheaply.** Use a few known games or eight maps. Require an
  observed mechanism. Investigate a direct gain even if the aggregate
  score is noisy. Drop ineffective ideas. An inactive idea needs a
  targeted test before calling it ineffective.
* **Challenge the weak spots.** Look for losses of income, missing
  defenders, delayed ages, heavier citizen losses and simple reversals
  on other rolls. Replay a failure before designing a narrower rule.
  Use information available to the AI. Never branch on a seed, player
  number, future event or offset. Test the combination separately.
* **Freeze and confirm.** Use fresh maps. Claim a consistent general
  improvement only if both the average and the weak games improve,
  the result survives removing any one map, and the outcome and
  citizen checks support it. A narrow tactic can ship on a robust
  improvement in the affected fights. Document uncertainty in the
  game result and resolve demonstrated costs of the tactic itself.
  If the final test inspires another edit,
  it has become development data. Reserve new maps for that edit.

### What can change a default?

Commit the candidate and the test plan before opening the confirmation
maps. Name the primary outcome, the comparison, the time window and a
credible failure mode. Mark any later choice exploratory. Update the
[release ledger](CLASSIC_RELEASES.md) with the decision.

* **A correction or local tactic** needs a reproducible case where the
  count, order or engagement can be checked. Confirm the direct effect
  first. Use fresh games to look for breakage outside the case, including
  stalled work, greater losses elsewhere and callback errors. Keep a
  correct observation even when an old mistake accidentally helped.
  Test the helpful behavior as an explicit policy. A narrow rescue can
  improve without making the whole AI stronger.
* **Strategy and purchasing** need a frozen, fresh-map comparison.
  Use both seats, a fixed opponent and actual results through 300
  minutes for confirmation. Report the map-level win margin, unresolved
  games and the costs in the affected economy or army. Use a smaller
  screen to refine ideas first. For a mixed change, isolate the
  strategic part or apply this standard to the combination.

After a group of defaults, compare the release with its predecessor
and a fixed campaign anchor. Keep those opponents separate. Include
a predecessor mirror when measuring the effect of changing one seat.
Run short checks outside the main setting for failures and stalls.
Use the same resource and civilization settings across each comparison.
Map tests add coverage. Repeated offsets within a map diagnose
sensitivity. Budget errors, crashes and missing traces belong in the
report. Keep timeouts unresolved even when a predictor strongly favors
one side.

## Campaign registered after the first roll study

The first [1194 study](CLASSIC_RANDOM_DRAWS.md) and exploratory
comparisons on 1201–1216 informed these choices. The opponent in
those games was the earlier Classic. In this campaign both sides
start from `ccd7dcb191`, including the single hospital. Use the
same frozen simulator `21cd0102dd`, Low Continental, random
civilizations and 150 game minutes. Only experimental overlays get
the extra draws. Repeat zero, including an uninstrumented control,
and keep normal gameplay randomness unchanged.

| Question | First test | Evidence to look for | Main risk |
| --- | --- | --- | --- |
| [Early defense](CLASSIC_LARGE_RAIDS.md) | Call guards for six raiders on 989 P1 and 997 P1 | Fewer citizen deaths after the call | Pulling every available soldier into one fight |
| [Home reserve](CLASSIC_RAID_GUARD.md) | Halve a raid after a nearby worker hit on 908 P2 and 912 P1 | Protect citizens and return to normal launches | Leaving the enemy economy alone |
| [Wall repairs](CLASSIC_REPAIR_CREWS.md) | Skip distant trips under fire on 1124 P2 and 1135 P1 | Fewer workers killed after dispatch | Earlier breach and more deaths elsewhere |
| Local scouting | Survey unexplored land near town, or reserve one extra scout for a stalled town | Earlier iron staffing and more deliveries | Replacing the normal search or delaying citizens |
| Copper production | Use gold for mounted troops when iron is contested | More paid orders and fewer collisions with Spearmen | Slower Bronze or losing a useful bow force |

The historical cases are deliberate stress tests with today's scripts.
Compare offsets 0, 1, 5 and 10. A different opening from the original
study can remove the trigger. Keep these results separate.
See the [rematches](CLASSIC_ROLL_RETESTS.md) and the
[development decisions](CLASSIC_ROLL_DEVELOPMENT.md).

Use seeds 1217–1224 with offsets 0, 5 and 10 for the
[first fresh screen](CLASSIC_ROLL_SCREEN.md). Test P1 on seeds with remainder 0 or 1 modulo four, P2
otherwise. Use 1225–1240 with 0, 1, 5 and 10 for the next independent
comparison. Reserve 1241–1256 for a frozen candidate and further
consecutive blocks for additional tests. Use a second seat check for
a promising strategy before shipping. Record any attrition, including
games that ended before the intervention. If extra development is
needed, log the new plan before opening another block.

## Frozen defense confirmation on 1241–1256

[The 16-map comparison](CLASSIC_ROLL_PANEL.md) selected one
candidate. Use `earlycall`, `earlyanchor` and `earlysevere`
together, exactly as tested there, on top of `ccd7dcb191`.
Leave the opponent on that revision. Change neither costs
nor thresholds after opening a game. Test both seats on
all 16 consecutive maps, both policies, offsets 0, 1, 5 and
10. Use the same pinned simulator and 150-minute limit. Follow
every one-sided timeout through 300 minutes and verify the prefix.

Require the opening through the first Copper draw to match.
For an unchanged case require all ticks and gameplay events to
match. Score each seat at its last sample common to all eight
games. First average the four offsets, then the two seats, then
the 16 maps. For a worst case take the minimum of the four
offsets separately by seat and policy before averaging. Use
maxima for casualties and losses. Report whole-map intervals and
the range on omitting one map.

The development set showed fewer lost buildings, a smaller worst
citizen toll and some very large swings between rolls. Check
citizen deaths two and ten minutes after the first order, citizen
and building losses through the common sample, the weakest
workforce, military exchange and the usual advantage in deposits
after losses. Look for reversals by seat and offset. Reconstruct
the largest civilian regressions and distinguish types of
buildings lost. A change to walls alone does not establish
better home defense. Keep 1273–1288 separate for the scout
handoff, with the same seats, offsets and clocks.

## Frozen mining check

The [mining pilot](CLASSIC_MINING_BUDGET.md) gave a
consistent gain in deliveries on eight development
maps while the military exchange fell. If the broader
development test replicates the mining gains, confirm
the named version on 16 fresh maps, 1617–1632. Use the [checked
implementation](CLASSIC_MINING_REPLAY.md) unchanged.
Use `7284b8dc55` for the engine, scripts and data.
Both sides use the guard and fishing fixes. Compare
ordinary Classic against the mining rule in each seat,
with the opposing player always on ordinary Classic.
Keep 0, 1, 5 and 10 draws, 150 minutes and the normal
timeout procedure. Verify both orientations of the
zero-draw controls against one another. Do not alter
the policy after looking at a confirmation match.

The primary direct measure is gold plus iron delivered
through the common cutoff. Take the sum before choosing
the weakest roll. Support both totals with paid orders,
pre-bonus receipts, workers assigned and full-load trip
times from the same buildings. Check the two metals
individually, later ages and both seats. Keep the High
playtest map and other development openings out of the
estimate.

The strategy comparison is still the delivery lead after
unit losses. Use map means, within-seat minima, all
ordinary draws alone, whole-map intervals and one-map
omissions. Check home losses, collapses, citizen deaths,
military trade, completed buildings lost by both sides,
soldiers left, and wins and losses including verified
extensions. Diagnose large swings before deciding. Keep
a direct economic improvement distinct from losses
incurred using the larger economy.

## Frozen repair check

Skipping an uncovered land repair only during food
surplus (`fed`) improved the resource lead on both
1633–1640 and 1649–1656. The latter repeat improved
the workforce and army, but the military exchange fell.
Freeze the tested [food check](CLASSIC_FOOD_REPAIRS.md)
before viewing any of the following maps. Keep its
existing 60-step income and eight-plot condition.

Use seeds 1665–1680 with `7284b8dc55`, its data and
scripts and the verified profile-guided binary.
Classic versus Classic, Low Continental from Prehistoric,
random civilizations. One candidate seat at a time,
all four Copper offsets (0, 1, 5 and 10) and both seats
for every map. Compare `fed` to `home` with an ordinary
opponent. Confirm the two zero-offset controls agree.
Score at the common sample per seat through minute 150,
then extend all unilateral caps. Preserve one map as the
unit for estimates and omissions.

First measure exposure of the helper the policy stopped
sending. Track whether that worker survives, whether the
building is lost, and worker deaths and food received in
the first ten minutes. Then compare deaths to the common
sample, workforce, army, completed buildings, deposits
after replacement charges on both sides, the military
exchange, age timing and final outcomes. Show each seat,
all offsets, the worst offset per seat, the conventional
and reduced food valuations, medians and omitted maps.
Changing jobs can bring down both repairs and casualties
by losing the town. Require support in the short window
and in the larger economy and inspect any new defeats
before promotion.

## Frozen guard check

Retain the [worker exception to the pursuit limit](CLASSIC_GUARD_WORKERS.md)
on the same new maps as the repair confirmation,
1665–1680, with the same setup. Use the identical
ordinary control for each seat and offset. Keep
repairs and research ordinary. This is a separate
comparison with its own cutoff. The effects of both
rules together need a separate trial.

Against ordinary play, on 1649–1656 the exception
increased the remaining army by 383 and the workforce
by 185 over 32 draws. The military exchange was lower
by 3,650 despite that larger army. The lead improved
for five of eight map averages. Keep army, strength,
military exchange and worker losses visible individually.
Inspect deaths within town distance 12, between 13 and
24 and beyond 24, deaths with and without surplus food,
the first ten minutes and the remainder of the game.
Report median map, median draw, worst draws, omitted
maps, deliveries after replacement costs for both sides
and verified results for every unilateral timeout.
Do not promote based solely on fighting more or keeping
more soldiers alive.

## Live balance check for earlier mining

Keep the 1617–1632 experiment unchanged. The [budget
replays](CLASSIC_RESEARCH_PAYMENT.md) found two Metal
Working purchases and a Hardened Chisel purchase that
left less wood than intended on other maps. The fix
can move a payment by almost eight game minutes.

If the frozen rule improves metal delivery, check the
exact version intended for play on 1681–1696. Use the
same simulator revision, player scripts, resources, map
settings, two seats, four draws and checks as the
[frozen mining test](#frozen-mining-check). Apply
`stock-query.patch` to both players' simulator. Only
the candidate seat gets `roll-mining.patch` followed by
`roll-paymine.patch`. No Hand Axe rule and no changes to
guards or repairs. Use the existing guided build with
the live balance API. Verify the API on `origin/main`
and compare the precise script with the pilot before
enabling anything.

Check all special requests and the actual balance left
at payment. The selection rule requires eight assigned
workers on the affected metal from Bronze on, enough for
the normal purchase checks, 150 food and 100 wood left
after the upgrade. Confirm both metals, the combined
gain, mean and weakest draws, economic lead after losses,
worker survival and ages. Report the result under lower
food prices, including the whole-map omissions. Compare
the price of the troops lost to the buildings and enemy
income lost, and check every changed win or loss. Do
not pool these games with the earlier maps or select
which version to report by the score.

## Check the research queue at an age change

An isolated check during the [live balance comparison](#live-balance-check-for-earlier-mining)
found that advancing while a request waited for payment
could put the same technology on the candidate list a
second time. At 100 seconds and again at 402 seconds,
a model town with eight gold miners requested Metal
Working twice. The second request followed an age change
with only 299 food available before payment.

Keep the original `paymine` trial and report it as planned.
For deployment add `roll-mineonce.patch`. While rebuilding
the list from Bronze onwards, omit mining technologies
already in the research queues in the affected game modes.
Use the live balance API and the same research script
otherwise. Check a pending special order and a pending
ordinary order, successful and failed payment, the two
budget margins and all ten technology names. Check the
correction first on 1628 P2 +10 and 1681 in both seats.
Compare every corrected trial on 1681–1696 against the
original live trial, including extensions of the trial.
Check all inputs, reports, commands, events and ticks.
If a game changes, report both results and score the new
trial separately. Never count these repeated games as
additional independent evidence.

### Preserve the shuffle while checking requests

Stop the list filter at the first checkpoint. Seven of
eight replays on 1681 matched. On P2 with ten extra
draws the request for Hardened Chisel at 4,529,735 ms
waited through the advance at 5,162,891 and was paid at
5,444,927. Removing it from the refreshed list changed
the next random research order even after it was paid.
Both games won, one 26.6 minutes earlier. This is a
confound for the intended queue correction.

Keep the original refresh and shuffle order. Apply
`roll-checkmine.patch` to `paymine` and check a repeat
only when requesting a technology. Reject an ordinary
request when the same special order is still waiting.
Skip an already queued technology in the special choice.
Repeat the same checkpoint before proceeding to all
trial games. Score the eight list-filter games separately
from this second approach and the full panel. Keep the
live trial estimate fixed regardless of the outcomes.

**Result.** [All 131 replays matched](CLASSIC_MINING_LIVE.md#does-the-version-for-play-give-the-same-result).
The live balance check and the request guard shipped
together in `d0bfe824d1`.
