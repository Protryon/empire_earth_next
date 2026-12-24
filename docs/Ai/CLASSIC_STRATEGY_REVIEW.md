# Which promising Classic changes did we leave out?

**The next places to look are what the army attacks, who
leaves a defended site and what the economy actually buys.**
An aggregate score can miss all three. A siege unit can get
an accepted order that cannot hurt its target. Keeping a
worker home can save a life while a wall goes down. An army
can spend the gold it needs to reach the next age while an
unused pile of wood inflates its score.

This review follows [the review of negative averages](CLASSIC_HISTORICAL_REVIEW.md).
The [source table](results/classic_roll_old_influence.csv) contains
123 comparisons from 118 tables, with 1,877 pairs. Some reuse
the same towns, controls or policy. The numbers here count
comparisons, including repetitions. Several trials selected
towns where they expected a decision. Their gains do not
estimate the effect in a random game.

## What the first filter found

The lead is the difference in deliveries less the cost of
units lost, relative to the opponent. Each row below asks
what changed compared with that game's control. Use the
`deposit_net_advantage` rows and group by `source, trial`.
The median is across maps after averaging the pairs on each.
`map_low` is the lowest mean left after omitting one whole map.
`map_low_without` names the omitted map.

| Historical comparison | Count |
| --- | ---: |
| Positive average | 75 |
| Positive median map | 28 |
| Both positive | 25 |
| Both positive and still ahead after removing any map | 21 |
| Average still positive after any omission, median zero or negative | 25 |

The four positive comparisons sensitive to a map were
`goldcover`, `square`, `queuefix` and `quarry`. The queue
correction shipped in `e895f9c1fa`. Sensitivity is a reason
to inspect the mechanism. It does not veto a correction.

## Where the 21 went

| Comparisons | What changed | Disposition |
| ---: | --- | --- |
| 4 | Two [rematches](CLASSIC_GAME3_REMATCH.md) and [their other seats](CLASSIC_PLAYTEST_RECHECK.md) | Whole versions, with the older AI in the trial column. See the wood example below. |
| 3 | `postcenter` | Full coverage at the assigned [guard post](CLASSIC_GUARD_RANGE.md) shipped in `dba5e5f416`. |
| 1 | `safeyards` | [Safer production sites](CLASSIC_BUILDING_PRESSURE.md) shipped in `d75ce8945f`. |
| 1 | `queueclear` | [Foundation and pending order checks](CLASSIC_FOUNDATIONS.md) shipped in `35237ed6f4` and `1bf0016232`. |
| 1 | `keepup` | [Keep upgraded soldiers in their groups](CLASSIC_ARMY_IDS.md) shipped in `3ffe3aa346`. |
| 1 | `capshortcrew` | The narrower [crew correction](CLASSIC_CAPITOL_CREWS.md) shipped in `17d6711a3e`. |
| 1 | `rallyhome` | The [force count correction](CLASSIC_MILITIA_COUNTS.md) shipped in `258c8fd9c8`. The extra raid hold added no change on the original replays. |
| 1 | `claimpost` | Combines the shipped guard radius with a pursuit limit. Separate the effects of the two rules. |
| 8 | The five decisions below | Revisit the decision and its consequences. |

On the [32-seat comparison](CLASSIC_GAME3_REMATCH.md),
591,083 of the older AI's extra 692,125 deliveries were wood.
It also held 531,902 more wood at cutoff. It lost 882 more
citizens in combat, reached Bronze in three fewer seats and
had 149 fewer soldiers left. That explains why replaying
an older version as a single candidate would mislead us.
A wood surplus across many games can still hide individual
towns short of wood.

## Five decisions behind the other eight comparisons

| Trials | Useful evidence | What to test next |
| --- | --- | --- |
| `rimkeep` | A home pursuit limit did well on selected maps. On fresh maps it cost 394 more citizens. The [worker exception](CLASSIC_GUARD_WORKERS.md) recovered 358. | Compare pursuit with a nearby worker in danger and pursuit with nobody to protect. Count worker survival and troops both sides still have. |
| `fixguard` and `shorecover` | [Sending repair crews under fire](CLASSIC_REPAIR_TIMING.md) risks the workers. Skipping exposed jobs in well-fed towns saved [218 citizens](CLASSIC_FRESH_DEFENSE.md) in a fresh test. | Follow the triggering fight, tower and repair crew. Check whether a tower was saved and whether it fired. |
| `lastfour` | The [emergency budget](CLASSIC_EMERGENCY_QUEUES.md) looked useful on selected towns. Only 1198 changed on the next 16. It saved three citizens at a cost of 42 extra soldiers lost. | Trace the first purchase to a trained defender, its arrival and a living worker. Separate ordering too late from choosing the wrong unit. |
| `syncpay` | An [income forecast](CLASSIC_INCOME.md) gained 16,371 mean lead but delayed Dark by 11:43 across 11 pairs and missed it once. | [Separate citizens and soldiers](CLASSIC_ROLL_DEVELOPMENT.md#revisit-spending-during-an-age-request-with-job-based-hiring). At the original payment time reconcile each missing resource with spending and deliveries. |
| `frontbuild` twice and `frontstore` | [Limiting long trips](CLASSIC_REPAIR_WALKS.md) saved workers. On [fresh towns](CLASSIC_TOWN_DEFENSE.md) deaths far from home after a repair order fell from 113 to 51. | [Follow the actual helper](CLASSIC_ROLL_DEVELOPMENT.md#send-one-worker-first-on-a-long-repair-trip) and the site. A delayed builder can be a good trade or strand a foundation. |

## Rarer decisions and results that can reverse

A zero median is common for a rule that seldom runs.
`turngranary` improved the lead on six of 17 maps and hurt
none. It [now runs by default](CLASSIC_GRANARY_RETRY.md).
Other examples include [berry staffing](CLASSIC_SHARED_FORAGE.md),
[unit upgrades](CLASSIC_ARMY_PRICES.md) and
[emergency defenders](CLASSIC_DEFENDER_INCOME.md).

The [smaller raid](CLASSIC_RAID_GUARD.md) after a worker was
hit is worth another look. On the 16-map historical row for
`nearhalf`, five improved and none declined. On the other
seat of 908, a lead in surviving soldiers at minute 150 hid
an enemy that already had 39 more workers and 35 more
soldiers than in the control game. By minute 210 our side had lost
338 citizens against 127 in its own control. Compare
[keeping soldiers already fighting near town](CLASSIC_ROLL_DEVELOPMENT.md#when-a-raid-launches-during-a-home-fight)
with shrinking a party after any recent hit.

## How to decide

1. Show that the old rule was actually reached. Use an
   observer with identical commands, events and simulation
   ticks. Report opportunities, changed orders, unchanged
   pairs and full denominators. After the first different
   event, units with the same ID can be unrelated.
2. Test the first practical effect on the same clock. Did
   the soldier hit a valid target, did a builder get there,
   did a farm deposit food, and did raiding disrupt an
   enemy mine? Look at the next decisions before attributing
   a late loss to the first choice.
3. Retain worker deaths by phase, lost output, military
   exchange, economy, both forces still available, ages and
   the result. Test how the conclusion changes when spare
   food loses value. A later food surplus cannot replace
   worker time lost during a collapse.
4. Compare the average, median map and lowest average after
   dropping a map. Show conditional results alongside all
   seeds. Replicate on different towns, both seats and
   multiple draws. Evaluate changes with the same effort
   even when an outlier is favorable.
5. [Check predictions against wins](CLASSIC_ROLL_DEVELOPMENT.md#check-which-measurements-anticipate-a-later-win).
   An unresolved game is still open. A score that predicts
   which player will win can still pick the wrong rule when
   both versions win from a favorable start.

## Reproduce the new pilots

Use the [mining replay setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game`, with both `git archive` commands using `d0bfe824d1`.
Set up only `home` in the loop that creates the initial arms.
Use the [guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of that release, which already contains the balance query.
Keep `EE_AI_EXP=deposits,spending`. Define
[`make_arm`](CLASSIC_MINING_LIVE.md#reproduction) in the
same shell. Every overlay is private to the tested player.
This freezes the control even if a later build changes the
same files.

```bash
make_arm rolling roll-rolling
make_arm fixedpay roll-rolling roll-fixedpay
make_arm jobpay roll-rolling roll-fixedpay roll-jobpay
make_arm trooppay roll-rolling roll-fixedpay roll-trooppay
make_arm replacepay roll-rolling roll-fixedpay roll-jobpay roll-replacepay
make_arm shortpay roll-rolling roll-fixedpay roll-shortpay
make_arm nearhalf nearhalf
make_arm holdline roll-holdline
make_arm frontbuild onecrew followfix frontbuild
make_arm frontstore onecrew followfix frontstore
make_arm shade roll-shade
make_arm coverkind roll-shade roll-coverkind
make_arm aimwatch roll-aimwatch
make_arm hitonly roll-hitonly
make_arm letdog roll-hitonly roll-letdog
make_arm standby roll-hitonly roll-standby
make_arm weapons roll-weapons
make_arm checkaim roll-weapons roll-checkaim
lua "$p/shade_tests.lua" "$work/arms/rngcoverkind00/lib/groups.lua" coverkind
lua "$p/group_weapon_tests.lua" "$work/arms/rngweapons00/lib/groups.lua"
pilot_bank=$work/spend
pilot_games() {
    local seed=$1 draw=$2 arm bank=$pilot_bank seat=$((1+$1%4/2))
    shift 2
    if [[ $seed == 1323416794 ]]; then
        seat=2
        bank=${pilot_bank}High
    fi
    for arm in "$@"; do
        game "$bank" "rng$arm$draw" "$seed" "$seat" 9000
    done
}
for seed in {1713..1720} 1323416794; do
    pilot_games "$seed" 00 home rolling fixedpay jobpay trooppay replacepay shortpay frontbuild frontstore nearhalf holdline
    if [[ $seed != 1323416794 ]]; then
        pilot_games "$seed" 00 shade coverkind
        pilot_games "$seed" 05 home rolling fixedpay jobpay trooppay frontbuild frontstore
    fi
done
pilot_games 1714 00 letdog
for seed in {1721..1728}; do
    for draw in 00 05; do pilot_games "$seed" "$draw" home jobpay; done
done
for seed in {1713..1728} 1323416794; do
    pilot_games "$seed" 00 aimwatch hitonly standby weapons checkaim
done
mkdir -p "$work/coverkind"
python3 -I "$p/copper_decisions.py" "$pilot_bank" "$work/coverkind/games.csv" coverkind {1713..1720}
python3 -I "$p/copper_weapon_targets.py" "$pilot_bank" "$work/weapons" weapons {1713..1728} --verify checkaim
```

For the [tower exception](CLASSIC_TOWER_COVER.md#test-the-real-siege-exception)
the earlier two maps use an older control. The [weapon
correction](CLASSIC_ROLL_DEVELOPMENT.md#check-the-ground-weapon-correction-on-fresh-maps)
reserves 1729–1744 for testing both seats. Keep the single
High game separate from every Low average.
