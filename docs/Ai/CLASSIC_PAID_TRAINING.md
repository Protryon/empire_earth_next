# How much did a town commit to one production queue?

At minute 75 of [game seven](CLASSIC_GAME_7.md), Yellow had 1,398
food and 1,084 gold immediately before the first charge. In 7.182
seconds Stable 50332610 accepted eight War Elephants and eight
Horsemen. The last receipt left **18 food and 2 gold**. Their combined
list prices are 1,440 food and 1,120 gold. Gathering continued during
the purchases. These units represented 728 seconds of work at base
rates. The AI requested Dark at 78.9 minutes and funded it at 95.8.
The delay could have other causes too.

The [training reader](../../tools/classic_ai/production_bursts.py)
reports the busiest ten seconds at each building in each epoch. Run
it from the checkout against a single match.

```sh
python3 tools/classic_ai/production_bursts.py ~/game-7.log --player 3
```

Look for the largest `units` column. Require an accepted train command
with a selection hash matching the single reported producer. Count
the number admitted by the simulation, including partial batches.
`total_units` covers the whole epoch at that building. Use the last
receipt's food and gold for the actual remaining stocks. The database
supplies the unit's primary producer type, standard price and work
time. Actual prices and speed can differ. A burst measures how fast
the AI paid. A unit might already be training, finish, be replaced
by a newer version or be refunded.

## How often it happens

Read the [Bronze receipts](results/classic_pace_queues_bronze.csv) in
the 48 candidate seats of the [Copper trial](CLASSIC_COLUMN_READINESS.md)
through each paired sample. Count only sites with at least one
accepted order in Bronze.

| Producer | Sites | Median peak | Peak ≥4 | Peak ≥8 | Largest peak | Units ordered |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Barracks | 130 | 2 | 20 | 7 | 42 | 1,910 |
| Stable | 59 | 1 | 4 | 1 | 25 | 592 |
| Archery Range | 91 | 1 | 8 | 0 | 7 | 1,114 |
| Siege Factory | 37 | 1 | 0 | 0 | 1 | 104 |

At least four units in ten seconds occurred in 23 seats. Eight or
more occurred in five. The four largest bursts involved just three
seats. On 55219 seat 1, one Stable accepted 24 Horsemen and a Bronze
Spear Cavalry on the same tick. The last preceding sample recorded
1,625 gold. The cavalry cost 1,500 gold at list price. The town
requested Dark less than half a minute later.

A large order can be a defense request. At 106.4 minutes on 55215,
seat 2 had two soldiers. Two new counter groups requested 61 and
19 recruits. Barracks 33555022 accepted three Phalanxes and 39
Short Swords in one tick, then one more Short Sword later. The
building fell 610 seconds after the burst. Between the loss report
and the next AI event, food rose from 6,383 to 7,343 and iron from
1,191 to 2,151. Both increases match 32 queued units at list price.
[Building destruction](../../crates/ee_sim/src/units/unit/cu_body/death.rs)
can [refund waiting orders](../../crates/ee_sim/src/units/unit/cu_cargo/production.rs).
The stocks are evidence of tied-up resources. They cannot establish
an exact casualty or completion count.

## Two targeted comparisons

Keep the same unit requests, prices and urgency. In the first test,
fund at most three recruits per Stable, counting work already in
progress. In the second, use the same limit at the Barracks and
Archery Range. Restrict both changes to the Bronze Age on the
Standard Prehistoric land opening. Keep the direct emergency passes
at idle sites. Recheck the open requests when space becomes available.

Use `67653402f0` as the reference policy. Test `4753fdef30` on the
eight highest Stable peaks, breaking ties in map and seat order.
Test `e9adff986f` on the highest Barracks or Archery Range peaks,
taking one seat per map. These games have been chosen to show the
mechanism. Check the first affected command, Dark timing, spending,
military and civilian losses, surviving armies and workers, exchange
and the result. The [older Copper test](CLASSIC_BRONZE_QUEUES.md)
showed the risk of restricting a defender when miners are missing.
Look for towns that get stranded in a defense with no replacements.
