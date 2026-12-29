# Ideas for a stronger Classic: pace before polish

Written on 2026-12-29 after the [method review](CLASSIC_METHOD_REVIEW.md)
and the two release comparisons that tied their predecessor
([December 28](CLASSIC_RELEASE_2026_12_28.md), [coverage](CLASSIC_RELEASE_COVERAGE.md)).

**The claim.** Classic is still paced by the original game's clocks,
and most recent work polishes behaviour inside that pace. The next
real gain in strength is more likely to come from changing the pace
than from another rescue rule.

**Basis.** These are ideas from reading the scripts, the rules data
and the published results. No games were run. Not all of `classic_lua`
was read. Check each premise in existing logs before building anything.

## 1. Advance ages on readiness, not on a timer

- `data/db/dbcpbehavior.csv` sets `epoch_frequency` to 50–70 minutes.
  `P.set_next_advance` in `purchasing.lua` draws from it, scaled by
  difficulty. Prehistoric runs on a fixed 30-minute span (`stone_span`
  in `aipersonalities.yaml`).
- The logs match: 13 of 16 seats reach Copper by minute 60
  ([generations](CLASSIC_GENERATIONS.md)), and 30 of 41 reach Dark by
  the end of 210-minute games ([land crews](CLASSIC_LAND_CREWS.md)).
  It is also why games take 150–300 minutes.
- Two exceptions already exist and helped when added: `CATCH_UP`
  (an enemy an epoch ahead) and `ORDER_AFTER_MS` (a full army). Make
  readiness the rule: advance when the worker target is met and the
  cost is within a few minutes of income.
- Keep difficulty as a scale on those thresholds, so Easy stays slow.

This is the change most likely to matter. The one recent change that
moved wins, [earlier mining](CLASSIC_LATE_WINNERS.md) with 14 more,
was also a change of economic pace.

## 2. Close the worker gap to a human

- In [Game 6](CLASSIC_GAME_6_REMATCH.md) the owner had 164 land workers
  at 75 minutes. Classic averages about 106 at 60.
- The ceiling is `citizen_percentage` 0.45 of population, rising to
  `max_citizen_share` 0.7 only when the job count supports it
  (`P.wanted_citizens_now`).
- Measure three things in existing logs first:
  - seconds a Town Center sits idle while the town is below target;
  - how long food sits above the price of a citizen;
  - when the second production site appears.
- If idle time is large, the fix is continuous citizen production and
  earlier extra centres, not a higher ceiling.

## 3. Attack on strength, not on a schedule

- `set_next_attack` in `strategy.lua` launches every 14–17 minutes
  after a first delay of 20–40.
- Classic already sees enemy forces (`sees_all`). Launch when it has
  local superiority at the target and hold when it does not.
- Add a close-out mode. Once the army ratio is decisive and the enemy
  is shrinking, commit everything with siege at production buildings.
  This addresses games that are won but take another hour.

## 4. One budget instead of many reservations

The [ledger](CLASSIC_RELEASES.md) has a growing family of rules that
protect the price of one thing: the last gold for Dark, metal for one
gun, the first ship, the first fighter, an imminent advance. Each fixes
a real case. Each is also an exception to an allocator that does not
plan. A single list of earmarks by priority (workers, age, standing
army, one-off items) would replace them and remove their interactions.

## 5. Stop raids from landing, rather than rescuing workers

The rescue rules save lives but cost work and leave a smaller late
army, by their own results. Stationing the home reserve between the
enemy and the exposed woodline or mine, or a tower at each remote work
site, addresses the cause. This is the most speculative idea here.

## 6. Drop the original's CPU throttles

`max_enabled_managers` is 4 with a 30-second `enable_interval`, and
strategy takes one decision per step. These look like performance
limits from 2001. Check whether they still delay reactions, and remove
them if so.

## How to work on this cheaply

Ideas 1 and 2 resolve in the first 30–60 minutes of a game, so they do
not need 300-minute panels. A pace sheet per game is enough to tune
against the Game 6 numbers:

- time to each age;
- workers at 15, 30, 45 and 60 minutes;
- idle Town Center seconds;
- unspent stock.

Full release panels then confirm the result under the
[strategy rule](CLASSIC_ROLL_PROTOCOL.md#what-can-change-a-default).

## Decided by the owner (2026-12-29)

Classic should be driven by state and should be harder. The current AI
is trivial for a human to beat. A Classic that is much faster and
harder at the same difficulty label is the intended result, not a
risk to avoid. There is no need to preserve the original timers'
pace. Difficulty can still scale the readiness thresholds so the
levels stay distinct.
