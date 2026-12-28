# Classic release comparison, December 28

This is the plan for a fresh check of the default at `3287277b25`,
following the [method review](CLASSIC_METHOD_REVIEW.md). Register the
test before starting any of these maps. The existing 41 starts, the
blocked-route experiments, the owner's games and the 3952–3967
self-play screen are development evidence. Keep them out of this test.

## Question

Does current Classic win more often than it loses against the release
immediately before land withdrawals and emergency hiring? Could the
towns be saving a few workers while losing fights, missing the next age,
or failing to finish a beaten enemy? The December 19 comparison measures
the whole campaign. It cannot isolate the latest change.

## Frozen games

Use the [PGO simulator and logging settings](CLASSIC_WOODLINE.md#reproduce)
with binary SHA-256
`486039842f89a740b761cbdb3b49504b10b1604477ed291a9664790f18651786`.
Use the same runtime and data for both seats. Stage the Classic Lua
files and private `lib/groups.lua` and `lib/tactics.lua` from each
revision. Other shared libraries come from the current runner.
Check the actual scripts, map settings, starting resources, players
and civilizations. Use the engine defaults for privileges with no
additional cheats.

These comparisons measure Classic against Classic with the same
built-in advantages on each side. The [manifest](../../data/ai/ais.json)
enables `sees_all` and `fills_garrison` independently of `cheats=none`.
For example, `ai.enemy_force` and `ai.player_file` can include unseen
troops and `ai.garrison_fill` can increase a garrison without sending
a citizen inside. The AI manifest flag does not set the player's
reveal-map flag. Ordinary contact queries such as `ai.seen` still use
the player's sight. See the [intelligence queries](../../crates/ee_sim/src/ai/units_bind/places.rs),
[contact queries](../../crates/ee_sim/src/ai/units_bind/reads.rs)
and [garrison order](../../crates/ee_sim/src/ai/units_more.rs).
Human matches and local duels with player limits answer different
questions.

Use all seeds 48001 through 48032. Play Small Continental from
Prehistoric, two players, Medium, balanced, random civilizations
held on their original seats, normal draws, 44 physics steps per
second, samples every 30 seconds. Use High resources for seeds
with remainder 0 or 3 modulo four and Low otherwise. Stop at a
real outcome or 18,000 seconds. Keep every map, including games
without any new order.

| Opponents | Games per map | Role |
| --- | ---: | --- |
| Current `3287277b25` versus previous `350e18bf74`, both seats | 2 | Primary release result |
| Current versus December 19 `7901a983cd`, both seats | 2 | Long-term comparison |
| Previous versus itself | 1 | Common control for the two single-seat changes |

The 160 games represent **32 maps**. Do not pool the opponents or
count the same control twice as independent evidence. Record crashes,
missing reports, instruction failures and the responsible seat and
time. An engine or script failure cannot win a game in this analysis.
Retain the failure in the ledger. Exclude broken pairs from scores and
show completeness. Retry infrastructure failures without changing
settings. Never substitute a nicer map or increase the old AI's budget.

## Decisions and reporting

* **Primary** — on each map take current wins less losses divided
  by two against the previous release by minute 300. Show wins, losses
  and unresolved games separately at 150, 210 and 300. An unresolved
  game contributes no win or loss. It remains unknown. Use the same
  endpoint separately for the anchor.
* **Strength of evidence** — give each complete map equal weight.
  Report the mean, median, positive, tied and negative maps, an exact
  two-sided sign test excluding ties, and the range after omitting
  any one map. Resample whole maps 10,000 times with seed 48001 for
  descriptive 95% intervals. A small lead with weak evidence stays
  inconclusive. Inspect individual collapses. Keep the full result
  even if a particular policy never fired.
* **Mechanism and risk** — compare each current seat with its own
  seat in the previous mirror. Check history up to the first different
  command. Identify the order, the actual workers saved or hired and
  the next ten minutes of fighting. At common cutoffs report citizen
  casualties, surviving citizens and army, advances, nonwood income,
  raw and income-adjusted military exchange and net lead excluding
  wood. Separate late effects from immediate worker survival.
* **Can we predict a finish?** Freeze the [recent metal rule](CLASSIC_LATE_WINNERS.md).
  Among games open at 90 minutes predict the winner by gold plus
  iron delivered during the preceding ten minutes. Repeat at 120
  and 150 as secondary checks. Report correct, wrong, tied and still
  unresolved per opponent. Count identical trajectories once per
  comparison. Test changes in the prediction against actual reversals
  where available. Never use the prediction to assign a victory.
* **Endgame** — for games still open at 300 minutes, inspect the
  weaker side's remaining buildings, land workers, army and boats.
  Identify what legally keeps it alive before proposing a change to
  search, targeting or resignation. Check the historical 3047 case
  separately.

Do not edit the candidate after starting this comparison. Publish the
result even if negative. A later change based on these games needs new
maps. This test can challenge an existing release. It cannot confirm a
later prototype, a different map type or a different difficulty.

## Results

The plan above was committed at `c8ac01f940`. **The latest release
tied its predecessor on outcomes. The campaign as a whole beat the
December 19 release decisively.** These maps now count as development
data for any follow-up.

[All 160 games](results/classic_release_20261228_games.csv) ran on
the same simulator. 159 completed cleanly. On 48024 with current in
seat two, December 19's militia exceeded 300,000 instructions in
the micro callback at 8,287,403 and 8,333,915 ms. Both seat orders
of that comparison are out of every score. All 32 primary pairs
and mirrors remain in.

| Opponent | Complete maps | Minute 150 W / L / open | 210 | 300 |
| --- | ---: | ---: | ---: | ---: |
| Previous | 32 | 10 / 9 / 45 | 26 / 26 / 12 | 28 / 28 / 8 |
| December 19 | 31 | 41 / 0 / 21 | 52 / 0 / 10 | 58 / 0 / 4 |

| Minute 300 by map | Mean | Median | Positive / tied / negative | Sign p | Bootstrap interval | Omit one map |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Previous | 0 | 0 | 1 / 30 / 1 | 1 | −0.047 to 0.047 | −0.016 to 0.016 |
| December 19 | 0.935 | 1 | 30 / 1 / 0 | 1.86 × 10⁻⁹ | 0.855 to 1 | 0.933 to 0.967 |

Only two primary games changed endpoint from the previous mirror.
On 48002 seat two went from open to a loss. On 48027 seat one went
from a loss to open. No decided winner reversed. With so few
informative maps a tie gives little evidence about small changes.
We did not set an equivalence margin. Keep 300 minutes for release
checks and count open games.

### Where play changed

[Paired histories](results/classic_release_20261228_effects.csv)
compare each changed seat to the same seat in the previous mirror.
The first different order was a land withdrawal in 24 cases on
21 maps, an earlier hire in 12 and an earlier **previous** hire in
one. The other 27 went the entire game without a change.

* Of the same 114 cutters, **27 → 4** died in the first minute and
  **49 → 26** in ten. For the latter, averaging within each affected
  map first, deaths fell on 12 maps, tied on six and rose on three.
  Mean change −0.95, median −1, omit one −1.1 to −0.8. All friendly
  land worker deaths in these windows fell 569 → 467, enemy deaths
  rose 53 → 78, military exchange rose 5,690 → 7,920 and nonwood
  deliveries rose 131,400 → 132,606. Town deaths have wider
  uncertainty, with a map bootstrap interval of −8.95 to +0.98.
* Eleven of the twelve earlier hires had ten minutes of follow-up.
  On 48032 seat one won before ten minutes elapsed. Count that win
  above. In the other eleven, first-minute orders rose 0 → 32,
  ten-minute orders 200 → 246, friendly civilian deaths 60 → 116,
  enemy deaths 30 → 32 and nonwood deliveries 49,926 → 51,149.
  Exchange fell −385 → −3,640. The delayed case was 48006 seat one.
  [Separate removal tests](CLASSIC_LABOR_RECOVERY.md#removal-results)
  distinguish making a request from paying for it.

These are selected windows after a first change. Other rules can
act inside them. The table below returns to **all** 32 maps,
averaging seats at the latest common census for each matched pair.

| Measure | Previous | Current | Mean change | Median change |
| --- | ---: | ---: | ---: | ---: |
| Living land workers | 106.31 | 104.95 | −1.36 | 0 |
| Army | 81.47 | 84.06 | +2.59 | 0 |
| Land worker combat deaths | 129.91 | 127.78 | −2.13 | 0 |
| Epoch | 5.69 | 5.62 | −0.06 | 0 |
| Military exchange | 738 | 131 | −607 | −183 |
| Exchange adjusted for income | 899 | 700 | −199 | −42 |
| Adjusted exchange discounting stored wood | 991 | 1,123 | +132 | −103 |
| Nonwood deliveries | 106,493 | 108,174 | +1,681 | +722 |
| Net lead excluding wood | 2,837 | 5,362 | +2,525 | +1,796 |

Both reached Bronze in 56 seats, nine earlier, eight later and
39 unchanged, nine seconds earlier on average. Removing any one
map leaves delivery gains of 583 to 2,895. Net lead is less robust,
−959 to +5,003. On 48023 the two seats gained 74,515 and 146,575
in lead without flipping a winner. On 48014 seat one fell from 118
workers and 24 troops to 16 and two. Both runs stayed open.
Keep the narrow rescue and staffing mechanisms under observation.
These results cannot establish a general improvement to fighting.

For a rough pace comparison, current at 75 minutes averaged 127.8
land workers and 35.7 army on High, 116.6 and 42.8 on Low.
[Game 6](CLASSIC_GAME_6_REMATCH.md) had 164 and 73 for the human.
Map size, opponents and the number of players differ.

### Recent metal

Each entry is correct / wrong / tied / unresolved for games still
open at that cutoff. Duplicate trajectories within one comparison
count once. The same starts recur across columns and opponents.

| Match | Minute 90 | 120 | 150 |
| --- | ---: | ---: | ---: |
| Current vs previous | 53 / 0 / 0 / 8 | 49 / 0 / 0 / 8 | 37 / 0 / 0 / 8 |
| Current vs December 19 | 43 / 7 / 0 / 4 | 33 / 2 / 0 / 4 | 16 / 1 / 0 / 4 |
| Previous mirror | 27 / 0 / 0 / 4 | 25 / 0 / 0 / 4 | 19 / 0 / 0 / 4 |

At 90 minutes the primary comparisons with a mirror prediction
included 25 identical trajectories, 28 changed with the same metal
leader and winner, and eight unknowns. Those counts at 120 were
23 / 25 / 8 and at 150 were 18 / 17 / 8. We observed zero reversals
to test whether the proxy can detect a change of winner. Use metal
to choose which games to investigate. Counting predicted victories
would credit seven wrong calls at 90 against the anchor alone.

### Why games stayed open

All twelve scored open games still had buildings and surviving
units on the weaker side. See the final populations and boats in
the game table. The [earlier 3047 replay](CLASSIC_GENERATIONS.md#what-kept-3047-alive)
finished when the last warship went down.

We extended both December 19 games on 48017 to 390 minutes. Both
matched all 21,096 original simulation samples per game and their
orders through minute 300. With current in seat one, wood deposits
ended at 2,333,117 ms. At minute 39 all seven known trees were on
other land. Even with 23 known later, none were reachable in the
opening trace. By minute 390 only one worker, one soldier and one
building remained. With current in seat two, the last enemy building
fell by 18,180,012 ms. Eleven Emissaries survived to minute 390.
Their class is vital under the [survival rules](../../crates/ee_sim/src/units/players/game_over.rs).
A checkpoint there matched 1,500 ticks over the next 21 minutes.
Classic saw the survivors intermittently across water. The army at
home could not walk to them. This is a test for the forces that can
reach them. Keep both official results open.

### Reproduce

The published table is enough to rescore outcomes and recent metal.

```sh
python3 -IB tools/classic_ai/release_panel.py --read \
    docs/Ai/results/classic_release_20261228_games.csv
```

For a fresh run use the recorded runtime, the shared data and Lua
from `3287277b25`, the panel tools from this report and an empty
directory `$runs` on disk. Set `$exe` and `$data` as in the frozen plan.
Use Bash. Retain failed runs with their logs.

```bash
export EE_AI_EXP=deposits,spending
for entry in anchor:7901a983cd prior:350e18bf74 current:3287277b25; do
    role=${entry%%:*}
    rev=${entry#*:}
    mkdir -p "$runs/$role/lib"
    git archive "$rev" data/ai/classic_lua | tar -x -C "$runs/$role" --strip-components=3
    for lib in groups tactics; do
        git show "$rev:data/ai/lib/$lib.lua" > "$runs/$role/lib/$lib.lua"
    done
done
for seed in {48001..48032}; do
    resources=low
    if (( seed % 4 == 0 || seed % 4 == 3 )); then resources=high; fi
    mkdir -p "$runs/games/$seed"
    for game in 1-mirror 1-prior 2-prior 1-anchor 2-anchor; do
        base=prior
        if [[ $game == *-anchor ]]; then base=anchor; fi
        args=(--candidate "$runs/current")
        if [[ $game == 1-mirror ]]; then args=(); fi
        python3 -IB tools/classic_ai/local_duel.py "$runs/games/$seed/$game" \
            --exe "$exe" --data "$data" --seed "$seed" --seconds 18000 \
            --resources "$resources" --random-civ --candidate-seat "${game%%-*}" \
            --incumbent "$runs/$base" "${args[@]}" || echo "Inspect $seed/$game"
    done
done
python3 -IB tools/classic_ai/release_panel.py "$runs" "$runs/results" --seeds {48001..48032}
```

### Rescoring archived panels

Keep the `current` directory as a complete copy of Classic at the
release, including its two private libraries. The December 19 anchor
predates `strategy.lua` and `purchasing.lua`. It does not import
either file. The two manifests still contain these paths because the
runner stages the entire module tree. When rebuilding the expected
bytes, the scorer overlays the declared player on the frozen release.
Taking the missing files from a later checkout caused a mismatch on
an old panel. The full manifest check still applies.

For limited disk space each directory under `games/$seed/` can be
stored as a separate `.tar.zst` in its parent. For example, create
`1-mirror.tar.zst` there with the single top-level directory
`1-mirror/`. Keep all five games in one format. Use an on-disk
`TMPDIR` and have `zstd` on the search path for compressed games.
Use the same scoring command. Only one map needs to be unpacked at
a time. The scorer now includes the actual `first_order` on each
side of a change. A blank means that policy issued no order at
that instant, or that the pair never diverged when `first=same`.

The compressed replay of this entire panel reproduced all 39 columns
in all 160 game records and all 36 original columns in all 128
policy records, including the failed anchor case in the game table.
