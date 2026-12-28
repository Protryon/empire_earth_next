# Review of the Classic AI improvement method

An outside review of how the [Classic campaign](CLASSIC_AI_CAMPAIGN.md)
tests and ships changes, written on 2026-12-28 at `3287277b25`.

**Verdict.** The experimental craft is strong. The weak points are in
what gets measured and in the shipping bar. Each change is judged
carefully, but nothing routinely checks that the sum of changes is a
stronger, broader AI. The latest default did not meet the protocol's
own confirmation rule.

**Basis.** Read in full: the [roll protocol](CLASSIC_ROLL_PROTOCOL.md),
the campaign index, [generations](CLASSIC_GENERATIONS.md),
[late winners](CLASSIC_LATE_WINNERS.md), the [strategy review](CLASSIC_STRATEGY_REVIEW.md),
[Game 6](CLASSIC_GAME_6.md) with its [rematch](CLASSIC_GAME_6_REMATCH.md),
[land crews](CLASSIC_LAND_CREWS.md) and the default-changing commit
`1d8dd883e0`. The other ~380 documents were surveyed only by search,
so the counts below are approximate.

## Keep doing

- Paired games on the same map, seat and draws, with tick and command
  prefix checks, so a difference is caused by the patch.
- Extra-draw offsets to show how much one roll moves a game.
- Maps as the unit of analysis, leave-one-map-out, and reporting
  inactive pairs.
- Following the same unit IDs through the first changed order, and
  separating the local effect from the game result.
- Starting from the owner's playtests (Games 3–6) and reporting
  unfavourable numbers plainly.

## Pointers, most important first

### 1. Most games never finish, so decisions rest on proxies

- On the mining panel 73 of 128 pairs were unresolved at 150 minutes
  and 41 still were at 300.
- The mining gain of 14 wins only appeared at 300 minutes. At 150 the
  two policies had identical results.
- Make 300 minutes the default for confirmations, or validate "recent
  metal" on a fresh panel and then use it as the adjudicator. It
  predicted 74 of 76 winners, but on the panel it was derived from.
- Treat failure to close as a top defect. On 3047 the opponent had no
  buildings and one fishing boat, and the game was still open at four
  hours.

### 2. The shipping bar has drifted below the protocol

- The protocol says freeze, then confirm on fresh maps. `1d8dd883e0`
  became the default on 41 selected starts, nine of which shaped the
  rule.
- Its results: wins 9 against 8; net lead negative after dropping the
  best pair (−1,105); changed-pair median −2,768; farm and iron deaths
  up while woodcutter deaths fell.
- The shipped code is a simplification of the tested variant, checked
  on six replays.
- Use two explicit tiers. A mechanism fix ships on a targeted replay
  plus a non-regression run on fresh maps. A strategy change needs
  fresh-map confirmation.
- `tools/sim_sprt.py` already has a non-regression mode
  (`--gains=-0.1,0`). No campaign document appears to use it.

### 3. There is no standing end-to-end check

- The generations match (9 wins, 0 losses, 7 unfinished on 8 maps
  against December 19) is the only whole-AI evidence, and it ran once.
- Rerun it on fresh maps after every batch of shipped rules, against
  both the last release and a fixed anchor.
- Add knockout runs: disable one rule family, run the panel, and delete
  rules that do not pay. The strategy review found only 21 of 123
  comparisons robustly positive.

### 4. Coverage is one narrow slice of the game

- Nearly everything is Small Continental, two players, Classic against
  Classic, from Prehistoric, rarely past Dark or Middle.
- Later epochs, islands and navy, air, three or more players, teams,
  larger maps and Hard are effectively unvalidated.
- The rules carry tile-distance constants that may not transfer to
  other map sizes.
- Add a small breadth panel for non-regression only: crashes,
  `budget_exceeded`, stalls and basic outcomes.

### 5. The only opponents are Classic and the owner

- Every automated opponent is some version of Classic, which invites
  co-adaptation: rules that beat Classic's habits and nothing else.
- `ageofai` and `boom.lua` are no remedy. Both are far too weak to
  separate candidates and are likely to be removed.
- The owner's playtests are therefore the only outside check, and they
  are scarce. Get more from each one:
  - turn every finding into a saved position or scripted fixture that
    stays in the regression set, as the Game 6 worker fixture does;
  - keep a small league of past Classic generations (the December 19
    anchor, each release) as opponents, so a change must beat more than
    the current mirror;
  - track pace against the human reference. In Game 6 the human had 164
    workers and 73 soldiers at 75 minutes. Current Classic averages
    about 106 workers at 60.
- Before a playtest, list the two or three behaviours the owner should
  watch for, so one game answers specific questions.

### 6. Complexity is growing faster than evidence

- `classic_lua` went from 12.3k to 19.9k lines in nine days.
- The four largest files hold about 780 comparisons against numeric
  literals. One rule in the land-crews document has around ten
  thresholds.
- Move thresholds into named tunables with a link to their evidence, so
  they can be swept, ablated and modded.
- Record per-callback instruction use in every panel. The old militia
  already hit the budget once.

### 7. Statistics

- Compute is cheap (about 23–36× real time per game), so prefer 64
  fresh maps to 16 maps × 4 offsets × 2 seats. Offsets and seats are
  correlated and add little.
- Name one primary metric per change class and commit the plan before
  the results, so git order proves it.
- Pair differences are heavy-tailed. Lead with the sign test or the
  median over map means, or wins at 300 minutes, not the mean.

### 8. The record is too large to use

- `docs/Ai` is 86 MB: 393 documents and 4,121 CSVs. `tools/classic_ai`
  has 3,047 files, 2,017 of them patches against frozen revisions.
- Keep one ledger with a row per rule: commit, evidence document,
  panel, verdict, status.
- Move raw CSVs and dead pilots out of the main tree.
- The Lua tests under `tools/classic_ai` are not referenced by
  `rust_build.py gate`, `gates.sh` or CI. Wire them in.
- There is no `AGENTS.md`, so the protocol is not loaded by default.
  Put the short version there.

## Suggested next three steps

1. Run a fresh 32-map, both-seat, 300-minute panel of current Classic
   against the last release and the December 19 anchor.
2. Investigate why won games do not end.
3. Write the ledger and the two-tier shipping rule before the next
   default change.
