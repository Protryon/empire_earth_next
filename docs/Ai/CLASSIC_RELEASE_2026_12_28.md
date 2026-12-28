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
