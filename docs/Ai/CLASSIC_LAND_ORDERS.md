# Which paid soldiers count toward the land army?

An empty barracks and two paid frigates can look like two incoming
defenders. The [simulation](../../crates/ee_sim/src/ai/next_game.rs)
builds `army_count` and `army_strength` from armed land units and
land military heroes. Previously, Classic added every paid military
order in every domain when estimating the size of the field army.

The [queue query](../../data/ai/classic_lua/units.lua) still checks
the active trainee and each paid order behind it. Four calls in
[purchasing](../../data/ai/classic_lua/purchasing.lua) now select
land orders. They cover the field target, the thin metal defense,
the slow advance budget and the alternative defender. The general
military training budget continues to count all domains. Paid orders
stay in their original queues and the population limit still applies.

## What the correction actually bought

The [seven paired games](results/classic_paid_land_queue.csv) used the
same simulator and opponent with the new rule in one seat. On each
changed map the first different command trained one Phalanx. In the
old policy the next standing order was also for a Phalanx. The last
column measures the difference between accepted orders.

| Map | Time in ms | Field before order | Target | Time gained |
| --- | ---: | ---: | ---: | ---: |
| 3072 High | 5,777,864 | 35 | 36 | 5.13 s |
| 3073 Low | 6,201,089 | 32 | 34 | 117.99 s |
| 3575 High | 7,169,633 | 37 | 38 | 10.26 s |

On 3073 and 3575 the diagnostic recorded Bronze and Byzantine
Frigates respectively. A queue can appear in several reviews.
Each log line represents one observation. On 3569 the same
diagnostic reported none. On all three maps adding the diagnostic
alone preserved all 12,650 tick checks per map.

## Keep the count accurate and investigate the timing

The four unchanged games include the only win. The other six games
on each side reached the three-hour limit. The adjusted lead
declined in **all three changed games**. There is no evidence of a
general strength gain from this correction.

| Paired change across seven games | Mean | Median |
| --- | ---: | ---: |
| Net lead less stored wood | −12,209 | 0 |
| Net lead without wood | −11,766 | 0 |
| Raw military exchange | −300 | 0 |
| Income-adjusted exchange less stored wood | −2,548 | 0 |
| Citizen combat deaths | +38.9 | 0 |
| Workers alive | −15.7 | 0 |
| Army alive | −16.3 | 0 |

On 3073 at minute 102 both branches had 122 workers and 37 troops
against 210 and 80. At minute 110 the corrected side had lost 49
citizens against 51 on the old rule. Around minute 130 the enemy
reached the woodcutters and farms with Longswords and Trebuchets.
By minute 140 the two branches had 58 and 97 workers respectively.
The extra civilian losses on that map accounted for 208 of 272.
A longer wait before paying for more land troops needs testing
directly under pressure and under different rolls. Keeping a ship
in training should never be a prerequisite for such a wait.

## Reproduction

* Start with `8630744d23` in the tested seat. Use
  `a45d2e32fc` opposite, Prehistoric, Continental, the
  [replacement settings](CLASSIC_REPLACEMENT_WAIT.md) and 10,800
  seconds. Use High on 3063, 3072, 3575 and Low on 3073, 3561,
  3569, 3574. Use seat one on even seeds and two on odd seeds.
* Apply [landpaid](../../tools/classic_ai/pilots/campaign/landpaid.patch)
  for the correction. Apply [paidwatch](../../tools/classic_ai/pilots/campaign/paidwatch.patch)
  on top for the diagnostic, restoring all-domain counts while
  printing each excluded order. Compare the diagnostic with the
  correction on 3073, 3569 and 3575. The remaining controls use
  the equivalent `renewline` policy.
* Score with `tools/classic_ai/dispatch_panel.py` and
  `pilots/recovery/stone_profile.py` under the same directory.
  Check the first `army.refill` and the matching successful
  `next.cmd train` before the first different simulation check.
  The [mixed queue test](../../tools/classic_ai/paid_army_tests.lua)
  also covers heroes, siege, aircraft, space units, civilians,
  unsupported techs and empty production.
