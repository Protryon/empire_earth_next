# How costly is a citizen death after farms come online?

**An established farm economy often has enough food in storage
to replace a whole group. Check whether the lost workers still
have jobs, whether the town replaces them and what happens
to production.** Keep every death in the score. We found
examples where a higher tally went with larger workforces and
larger armies. Those gains did not always repeat.

## A comparison at the time of the loss

Use the most recent sample strictly before each land citizen
killed by the enemy, no more than 31 seconds earlier. Exclude
fishing boats and citizens consumed filling a building. Call
food production strong when the town has reached Copper,
has at least eight staffed farms and has delivered enough
food in the preceding five minutes to buy at least 15
citizens. This includes fishing and drop-off bonuses.
Take the food price from that player's paid orders.
This is a diagnostic threshold. It does not change the AI.

The [summary](results/classic_roll_food_summary.csv) covers
336 paired comparisons across 15 contrasts. Some reuse the
same games. Several test an old rule on older scripts.
Treat each row as a separate comparison. The first two
numbers are the average and median across maps of the
difference in deliveries after charging both sides for
lost units. Average paired differences within each map
first. Other columns are **totals across pairs**. Positive
means more for the trial, including more deaths.

| Rule and maps | Pairs | Mean lead | Median map | Deaths in strong food | Other deaths | Workers left | Troops left | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Horsemen 1201–1208 | 16 | +11,019 | +4,071 | +109 | −57 | +176 | +68 | −4,695 |
| Horsemen 1553–1560 | 32 | −6,453 | −6,912 | +125 | +89 | −253 | −250 | −13,590 |
| Train reinforcements 1545–1552 | 32 | +171 | −143 | −12 | +127 | −68 | −238 | −20,175 |
| Half-income limit 1545–1552 | 32 | +1,151 | +1,589 | −29 | +50 | −40 | −195 | −24,880 |
| Half-income limit 1561–1576 | 64 | −602 | −406 | −43 | +5 | +31 | +425 | +8,860 |
| Extra stone demand 584–599 | 16 | +2,902 | +6,396 | +249 | −231 | +61 | −273 | −21,935 |
| Extra stone demand 600–615 | 16 | −10,470 | −7,768 | +252 | −68 | +72 | −236 | −4,240 |
| First move home 1169–1184 | 16 | +2,415 | 0 | −133 | 0 | +102 | +123 | −4,325 |
| First move home 1185–1200 | 16 | +1,016 | 0 | +20 | −8 | −23 | −212 | −18,000 |
| Retire obsolete positions 713–728 | 16 | +5,088 | 0 | −11 | +88 | −33 | +148 | −8,565 |
| Land repair check 649–664 | 16 | +4,095 | +8,091 | −73 | +6 | +98 | +42 | +35,660 |
| Land repair check 665–680 | 16 | +3,638 | −1,039 | +127 | +7 | −150 | +177 | +17,560 |
| Land repair check 681–696 | 16 | −4,138 | 0 | +51 | +111 | −124 | −57 | +13,285 |
| Second tower 665–680 | 16 | +1,753 | 0 | +75 | +31 | −91 | +263 | +5,295 |
| Tower and repair 665–680 | 16 | +885 | 0 | +37 | +79 | −85 | +27 | +19,480 |

The [stone experiment](CLASSIC_TOWER_RANGE.md#mining-for-the-upgrade)
counted the unpaid price of the tower range upgrade in
miner demand. Both policies bought range and both were
free to spend their stone. The [raid change](CLASSIC_RAID_EXITS.md)
took one short step toward home before choosing waypoints.
The [repair rule](CLASSIC_REPAIRS_AND_STORAGE.md) skipped
sending an idle helper under visible fire when soldiers
and towers could not cover the job. It exempted docks and
ship attackers. The [second tower](CLASSIC_SECOND_TOWER.md)
offered a withdrawing citizen another nearby destination.
The [obsolete positions](CLASSIC_ARMY_VACANCIES.md) test
included a change to the production ledger.

The raid change merits another look at who gets home.
For the repair rule, separate the gains in military trade
from losses when towns are still getting established.
Keep testing training and protecting the new troops.
The food split alone gives little support for spending
more on reinforcement before farms are working.

## Do the results depend on this threshold?

The treatment can itself change the time spent above the
threshold. The [paired counts](results/classic_roll_food_paired.csv)
also check both versions at the instant of every loss.
For Horsemen on 1201–1208, the change was +136 deaths
when both qualified, −29 when only one qualified and −55
when neither did. The repeat gave +138, +82 and −6.
Across the [recorded worker time](results/classic_roll_food_games.csv)
in strong production on the repeat, the death rate rose
from 1.53 to 2.07 per thousand worker-minutes.

Vary the income threshold to two and four citizens per
minute, or the farm threshold to four and sixteen plots,
one at a time. The first Horseman comparison still added
between 67 and 157 deaths in strong production while
total deaths rose by 52. That conclusion is less stable
for the repair comparison on 681–696. The estimate ranges
from 44 fewer to 81 more against an overall increase of
162. On the second stone test, 52 extra deaths occurred
when *neither* version qualified, despite the trial's
own split showing 68 fewer outside strong production.
Keep the raw loss counts and the income of both sides.

## Paying for a recovery

Use the unchanged controls on 1561–1576 from the
[training repeat](CLASSIC_DEFENSE_RETESTS.md). Open a
[recovery window](results/classic_roll_food_episodes.csv)
at the first death during strong food production. Count
every death from that instant through the first sample
at least ten minutes later, even if food collapses. Count
accepted citizen orders before that sample from the first
loss onward. Compare land workers just before the first
loss and at the last sample. Wait until after that sample
before starting a new window. Deaths too late for follow-up
remain in the totals. Citizens trained and workers still
present can differ because orders take time, early orders
can finish during the window and other jobs consume citizens.

* Of 184 complete windows, in 167 the initial stock alone
  covered the nominal food price of every loss in the
  window. Other spending can use the same food.
* Of those 167, the workforce was still smaller at the
  end in 93. Classic ordered no citizens in 70 of those 93.
  In 69 of the 70 the land workforce met or exceeded the
  job target at every one-minute AI report. All 70 met
  the target by the last report. The smallest observed
  difference between population and cap was 64, before
  counting pending orders.
* In 66 of the 70 we also had a labor report within 62
  seconds before the first death. The target fell in 37.
  The patch count fell in 31 and the farm count in 26.
  These can overlap. Compare the five minutes leading
  into each opening sample with the five leading into its
  closing sample. Gold plus iron deliveries fell in 27
  and rose from 76,969 to 77,799 in aggregate.

The land target excludes boats. It includes twelve workers
beyond the estimated jobs. A loss can consume that surplus
or coincide with a site being dropped. These windows cannot
tell us what production would have been without the raid.

## Repeat of the Horseman preference

Use [1553–1560](CLASSIC_ROLL_DEVELOPMENT.md#fresh-work-on-the-close-calls)
with a rotating seat and 0, 1, 5 and 10 additional Copper
draws. The [original test](CLASSIC_ROLL_STRATEGIES.md)
had two offsets, an earlier baseline and a gain concentrated
on 1202. Here the [paired results](results/classic_roll_rider_again_games.csv)
use the latest sample shared by all eight games on a map.
The unmodified other player also uses Classic.

| Natural favorite | Pairs | Better / worse lead | Median pair | Extra own citizens killed | Extra enemy citizens killed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Simple Bowman | 14 | 1 / 13 | −13,812 | +208 | −365 |
| Maceman | 8 | 3 / 5 | −4,793 | +6 | +68 |
| Horseman | 6 | 0 / 0 | 0 | 0 | 0 |
| No Copper on 1556 | 4 | 0 / 0 | 0 | 0 | 0 |

Own casualties include all locations. Changing the favorite
does not require the town to recruit that unit immediately.
Over the [first ten minutes](results/classic_roll_rider_again_exposure.csv)
after a changed order, friendly deaths fell from 62 to 57
and enemy deaths fell from 83 to 52. Through the shared
cutoff, 28 reached Bronze in both groups with a median
difference of zero, 27 versus 24 reached Dark and 22
versus 17 reached Middle. The [median lead change](results/classic_roll_rider_again_influence.csv)
was −3,203 per pair and −9,728 per changed pair. Removing
one map never reversed the average. One game on 1559
[won later](results/classic_roll_rider_again_extensions.csv),
leaving each policy with seven wins, four losses and 21
unresolved games. Keep the random favorite.

## Reproduction

Use the [screen functions](CLASSIC_ROLL_SCREEN.md#reproduction)
to generate the new games. Retain the full game logs from
the recipes below, using one directory per named study.
Links to the old directories work. Keep the historical
executables, scripts and controls from each source.

| Directories under `$work` | Source |
| --- | --- |
| `first` | [Original favorites](CLASSIC_ROLL_STRATEGIES.md#reproduction) |
| `early_fresh` | [Training](CLASSIC_EMERGENCY_TRAINING.md#reproduction) plus the games below |
| `towns` | [Half-income repeat](CLASSIC_DEFENSE_RETESTS.md#reproduction) |
| `final`, `recent` | [Range](CLASSIC_TOWER_RANGE.md#reproduction) |
| `march`, `finals` | [First raid exit](CLASSIC_RAID_EXITS.md#reproduction) and [repeat](CLASSIC_HOME_HOSPITALS.md#reproduction) |
| `plot` | [Retired positions](CLASSIC_ARMY_VACANCIES.md#reproduction) |
| `metals` | [Repairs](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction) |
| `lookoutall`, `crewtest` | [Towers and repairs](CLASSIC_SECOND_TOWER.md#reproduction) |

For this report the last argument of each study is the
historical control folder. A dash selects the Copper
offset layout instead. Reuse existing controls.

```bash
campaign_arm rider none cav03_horseman
bank=$work/early_fresh
long=$work/early_fresh_long
out=$work/rCheck
for n in {1553..1560}; do
    for off in 00 01 05 10; do
        for arm in home rider; do
            run_game "$bank" "rng$arm$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1553..1560} --offsets 0 1 5 10 \
    --arm home --arm rider::cav03_horseman --versus home
follow() {
    python3 -I "$p/copper_outcomes.py" "$long" \
        --pair "$bank" "$out/games.csv" home rider "$@"
}
follow --plan > "$out/plan"
while read -r n seat i arm; do
    printf -v off '%02d' "$i"
    run_game "$long" "rng$arm$off" "$n" "$seat" 18000
done < "$out/plan"
follow > "$out/extensions.csv"
python3 -I "$p/copper_defenders.py" "$bank" "$out" home rider --spread
python3 -I "$p/copper_battle_losses.py" "$bank" "$out" home rider
for arm in rider; do
    python3 -I "$p/copper_stability.py" home "$arm" "$out/games.csv" > "$out/$arm.csv"
done
python3 -I "$p/copper_structures.py" "$bank" "$out/games.csv" "$out/structures.csv" --completed
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base home --roots "$bank"
python3 -I "$p/copper_influence.py" "$out" --games "$out/games.csv" --trial rider
python3 -I "$p/copper_food_losses.py" "$work/flow" \
    --study horses "$work/first" docs/Ai/results/classic_roll_riders.csv ward - \
    --study repeat "$work/early_fresh" "$work/rCheck/games.csv" home - \
    --study orders "$work/early_fresh" docs/Ai/results/classic_roll_training_games.csv home - \
    --study towns "$work/towns" docs/Ai/results/classic_roll_half_again_games.csv home - \
    --study stone "$work/final" docs/Ai/results/classic_range_funding.csv control bulwark \
    --study mining "$work/recent" docs/Ai/results/classic_range_jobs.csv control breakwater \
    --study withdraw "$work/march" docs/Ai/results/classic_pressure_raidlater.csv control selfplan \
    --study homeward "$work/finals" docs/Ai/results/classic_pressure_checkraid.csv control selfplan \
    --study obsolete "$work/plot" docs/Ai/results/classic_pressure_obsolete.csv control selfplan \
    --study labor "$work/metals" docs/Ai/results/classic_pressure_shore.csv control selfplan \
    --study help "$work/lookoutall" docs/Ai/results/classic_pressure_helper.csv control selfplan \
    --study tower "$work/lookoutall" docs/Ai/results/classic_pressure_post.csv control selfplan \
    --study both "$work/lookoutall" docs/Ai/results/classic_pressure_combined.csv control selfplan \
    --study crews "$work/crewtest" docs/Ai/results/classic_pressure_crewland.csv control selfplan
cmp "$work/rCheck/games.csv" docs/Ai/results/classic_roll_rider_again_games.csv
cmp "$work/rCheck/later.csv" docs/Ai/results/classic_roll_rider_again_later.csv
cmp "$work/rCheck/effects.csv" docs/Ai/results/classic_roll_rider_again_effects.csv
cmp "$work/rCheck/exposure.csv" docs/Ai/results/classic_roll_rider_again_exposure.csv
cmp "$work/rCheck/losses.csv" docs/Ai/results/classic_roll_rider_again_losses.csv
cmp "$work/rCheck/casualties.csv" docs/Ai/results/classic_roll_rider_again_casualties.csv
cmp "$work/rCheck/structures.csv" docs/Ai/results/classic_roll_rider_again_structures.csv
cmp "$work/rCheck/influence.csv" docs/Ai/results/classic_roll_rider_again_influence.csv
cmp "$work/rCheck/extensions.csv" docs/Ai/results/classic_roll_rider_again_extensions.csv
cmp "$work/rCheck/rider.csv" docs/Ai/results/classic_roll_rider_again_spread.csv
cmp "$work/flow/food.csv" docs/Ai/results/classic_roll_food_games.csv
cmp "$work/flow/episodes.csv" docs/Ai/results/classic_roll_food_episodes.csv
cmp "$work/flow/paired.csv" docs/Ai/results/classic_roll_food_paired.csv
cmp "$work/flow/summary.csv" docs/Ai/results/classic_roll_food_summary.csv
```
