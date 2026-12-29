# Keeping distant crews alive as the town grows

## Decision before confirmation

Compare Classic at `153dd2fa8d` with [the farm release](CLASSIC_FARM_TRANSITION.md)
at `0b94d03296`. Keep all results, including collapses and games that
remain open. Keep the player's map and all development seeds out of
these comparisons.

1. In Standard land openings using job-based hiring, from Copper
   allow workers up to 60% of the working population cap, bounded
   by the personality's maximum without reducing the prior share.
   The target remains reachable jobs plus boats and twelve spare
   residents. Use the same percentage at the military retirement
   check. Leave military demand and every actual population cap alone.
2. After the first crew on a mineral, require a functioning tower
   covering the site or two healthy soldiers within ten tiles for
   another job more than 40 tiles from home. Keep using this rule
   after Bronze. From Dark include stone. Troops moving through or
   attacking do not qualify as a garrison. Idle troops and troops
   on patrol do. Site and approach safety checks still apply.
3. When requesting or paying for mining research, check current
   permission. This fixes a repeat request after a change of age.
   Keep the original five-minute delay between mining requests.

### Two-player strength

Use 52501–52524. Repeat the [same setup](CLASSIC_FARM_TRANSITION.md#test-plan)
with a previous mirror and both changed seats, 72 games on Small
Continental. Use Standard Low and High, 12 maps each, Medium
difficulty and random civilizations. Each player starts with a
population limit of 600. The primary outcome is margin at victory
or minute 300, with open games scoring zero. Pair seats within maps.
Report 150 and 210 minutes too. Give the median, mean, direction counts,
weakest quarter, two-sided sign test, map bootstrap interval and
leave-one-out range.

Measure military strength, workers lost to enemies, metal deliveries,
raw and income-adjusted exchange and net deliveries after stock
growth at the shared endpoint. Inspect weak seats, reversals and
whether any gains are unused wood.

### Employment in three-player games

Use a separate set of 16 Medium Continental maps, 52401–52416.
For each seed run four 150-minute games. Use both 1,200 and
1,800 total population, giving each player 400 or 600. At each
limit compare the previous and candidate scripts in restricted
Blue. Both opponents always use the previous scripts. Examine
the per-map difference between these two policy effects. Use the
Game 6 civilization on even seeds and normal premade selection on
odd seeds. Use High resources for remainders 3 and 0 modulo four
and Low otherwise. This balances resources within each group.
Differences between civilization groups are descriptive because
their maps also differ.

Check the initial stocks, upgrades, players, population, opening
world and RNG, unchanged opponents and ticks before the first
different order. Count an unchanged game as a pair. Require whole
game agreement for such pairs. Identify script errors explicitly.
Do not combine three-player and two-player results.

At minutes 90, 120 and 150 compare land workers, army, combat strength,
food, iron and gold. The main economy measure at minute 150 is the
sum of census credits less positive stock growth for each resource.
It includes replacement spending. Check this against civilian deaths
on the map, mining deaths and the army. The safety measure is enemy
kills of citizens at all land jobs including idle workers.
Exclude garrison removals. Compare the same clock only when both games
reached it and report missing pairs. A higher worker target should
let a crowded town support more troops without a large rise in losses.
Require a credible improvement in employment or safety with no clear
loss of fighting strength before adopting the combined default.

Use the same build and tracing for all runs. Fix the settings and
seeds before starting. The extra limit and the previous scripts are
experimental controls, never inputs to a strategy rule.

## What led to the test

At a limit of 400 per player the first working cap is 360. A 45%
ceiling allows only 162 workers, **including boats**. At 600 it
allows 243. An identical town with 12 fishing boats can hit the
first limit at 150 land workers. The new rule allows up to 216 or
324 workers respectively, subject to the personality. A larger
limit alone does not create work. Only jobs the town counts and the
usual spare crew can raise the hiring target.

We watched an iron outpost in the lower-limit diagnostic on the
player's map. Around minute 90 a force passing through the patch
looked like cover to the dispatcher. Its soldiers were attacking
or moving. We matched the nine successful gather orders for patch
113 to individual worker IDs, later orders, iron receipts and deaths.
Neither of the two workers who changed destinations delivered iron.
The other seven all died on iron duty in under three minutes, two
on the way and five at the site. None delivered a load. Counting
more jobs like this one would waste both time and food.

We also saw Metal Working requested again after an age change on
52601, seat two, in an early mining trial. The queued order succeeded
once and the repeated order was rejected 25 times. With a live
permission check we saw one success and no refusals. This change
also applies to the ordinary mining schedule. We kept the separate
research timing experiment out of this test.

### Development games

[The eight-map pilot](results/classic_pace_crew_trials.csv) used
52301–52308, with Blue at 400 and two unchanged opponents. Each
row below gives the mean through minute 120. All eight pairs
reached this time. The versions are cumulative. The guard using
moving troops also counted those already fighting. The final pilot
only counted idle and patrolling soldiers.

| Blue policy | Land workers | Worked plots | Army | Strength | Iron delivered | Food credited | Used | Citizens killed | At mines |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Farm release | 151.2 | 57.6 | 62.1 | 384,246 | 12,996 | 35,607 | 70,312 | 50.2 | 25.5 |
| Raise the job ceiling | 179.4 | 69.5 | 75.2 | 531,664 | 13,106 | 37,112 | 76,276 | 52.0 | 29.0 |
| Guard after Bronze | 186.8 | 65.9 | 61.2 | 404,212 | 13,390 | 37,428 | 74,846 | 47.4 | 22.8 |
| Require idle troops or a patrol | 190.0 | 66.4 | 65.9 | 464,322 | 13,445 | 37,276 | 76,087 | 42.0 | 20.1 |

Compared with the farm release the last version used 5,775 more
resources on average, up on seven maps with a median gain of 3,681.
Wood after stock growth supplied 3,152 of the gain. Check both
spending and the resulting force. Spending includes rebuilding.
Strength rose on six maps. Citizen deaths fell by 8.25 on average
and four at the median, split four maps each way. These games helped
choose the rule and cannot confirm it.

### Returning to Game 6

[Blue on the player's seed](results/classic_pace_crew_player.csv)
keeps the [corrected lobby](CLASSIC_FARM_TRANSITION.md#blue-in-the-players-seat)
at 600 per player. These are separate three-way games. Each opponent
uses `d2b068eebd` in the first set and `0b94d03296` in the second.
The two opponents always match within each pair. Compare the final
censuses at minute 150.

| Opponents | Blue | Land | Boats | Worked plots | Army | Strength | Food | Iron delivered | Used | Citizens killed | At mines |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Before farms | Farm release | 197 | 10 | 90 | 194 | 5,023,282 | 67,590 | 28,621 | 140,341 | 105 | 85 |
| Before farms | Larger crew ceiling alone | 199 | 1 | 81 | 220 | 3,609,618 | 65,312 | 28,404 | 134,131 | 151 | 110 |
| Before farms | Candidate | 210 | 12 | 87 | 191 | 6,764,290 | 67,402 | 31,261 | 138,915 | 25 | 21 |
| Farm release | Farm release | 181 | 2 | 77 | 264 | 3,777,481 | 58,697 | 25,444 | 122,993 | 65 | 38 |
| Farm release | Candidate | 193 | 4 | 62 | 210 | 4,681,036 | 57,067 | 25,780 | 127,301 | 31 | 18 |

For comparison the player reached 247 land workers, nine boats,
77 worked plots and 149 troops, with census credits of 66,212 food
and 35,808 iron. Human orders and matching deposit events were
unavailable. The player's 177,428 total credits remain ahead of
167,649 and 151,309 in the two candidate replays.

The first set also includes the versions with moving troops
(`post203`), stationary guards (`station208`) and a stone guard
before Dark (`stone211`). Earlier coverage of stone left only 106
troops. The version with stationary guards and the final version
(`release`) agreed through the full tick trace. The permission fix
did not change a purchase in this game.

With newer opponents the candidate spent more and lost fewer
miners, but wood supplied the entire net gain in credited resources.
Food and worked plots fell. Enemy warships killed eleven fishing
boats and archers killed two more between minutes 111 and 124.
The four remaining boats include replacements. Sustained fishing
under fire remains a separate problem.

## Results

### Two-player games

The candidate drew level with the farm release. All
[72 games](results/classic_pace_crew_games.csv) finished or reached
the limit with no script errors. In 23 of the 48 changed seats the
trajectory matched the mirror. Open games count as zero.

| Minute | Won | Lost | Open | Positive / tied / negative maps | Mean margin | Median | Lowest six mean | Sign p | 95% interval | Leave one out |
| ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: | --- | --- |
| 150 | 9 | 6 | 33 | 3 / 21 / 0 | +0.0625 | 0 | 0 | 0.25 | 0 to +0.125 | +0.043 to +0.065 |
| 210 | 18 | 18 | 12 | 1 / 22 / 1 | 0 | 0 | −0.083 | 1 | −0.063 to +0.063 | −0.022 to +0.022 |
| 300 | 19 | 19 | 10 | 1 / 22 / 1 | 0 | 0 | −0.083 | 1 | −0.063 to +0.063 | −0.022 to +0.022 |

At [minute 90](results/classic_pace_crew_rollup.csv) both policies
reached Bronze in 41 seats. The [towns](results/classic_pace_crew_towns.csv)
averaged 46.2 and 46.8 staffed plots. Both had 40 seats at or above
32, equivalent in jobs to four full eight-plot granaries. The number
with at least ten fishing boats rose from 31 to 33 and the number
meeting both targets from 27 to 29. Troops rose from 54.3 to 56.7.
The [first 120 minutes](results/classic_pace_crew_phases.csv)
include 40 seat pairs still playing at that time. They averaged
63.0 and 64.5 troops and 12,159 and 12,008 iron delivered.

[Matched endpoints](results/classic_pace_crew_effects.csv) use the
last shared sample in each seat. All 48 seats enter both columns.
The last two columns average the two seat changes within each seed.

| Measure | Farm release | Candidate | Median map change | Higher / lower maps |
| --- | ---: | ---: | ---: | --- |
| Workers | 100.1 | 97.4 | −0.75 | 6 / 13 |
| Army | 78.6 | 76.5 | 0 | 9 / 10 |
| Strength | 5,522,681 | 5,832,067 | +33,441 | 12 / 11 |
| Citizens killed by enemies | 168.6 | 157.4 | 0 | 4 / 7 |
| Iron delivered | 24,273 | 23,273 | −138 | 3 / 18 |
| Relative exchange after stock growth | −1,156 | −2,038 | 0 | 11 / 11 |
| Net resource lead after stock growth | −3,071 | −4,424 | −155 | 9 / 13 |

Military exchange per seat fell from −551 to −628, or −1,009 to
−1,184 after weighting losses by income. Gold deliveries rose
0.1%. Deposits other than wood fell 1.4%. Wood deposits rose by
36,451 across the seats but wood put into storage rose by 50,609.
Total deliveries less positive stock growth fell from 6,142,782 to
5,983,071. The larger job ceiling never bound in this lobby. See
[iron crews](results/classic_pace_crew_iron.csv) and the
[iron account](results/classic_pace_crew_bonus.csv) for earlier samples.

* On 52514 seat one the previous win at minute 157 became an open
  game. At the same minute the candidate had 71 troops against the
  previous 228, though it had more combat strength.
* On 52522 seat two an open game became a win at minute 284.
  Civilian combat deaths fell from 409 to 146, nearly half of the
  total reduction across all seats. The candidate had 126 troops
  against 85.
* Both seats on 52510 stayed open. Seat one finished with just one
  worker and no army against 96 workers and 29 troops previously.
  Seat two improved its resource lead but worked less iron. At minute
  100 it rejected the deposit at (65,21) for lack of cover, where
  the previous policy had six assigned. The two seats account for
  30,615 of the 48,012 missing iron. Even without this map the
  reduction spans many towns. Preventing a dangerous assignment
  leaves a separate job of securing the next mine.

### Three-player games

All 64 games passed the checks on the lobby, opposing scripts and
simulation before the first changed order. All 32 pairs reached all
three [censuses](results/classic_pace_crew_population.csv). At 600,
two maps had no changed order or tick. Each cell below shows the
farm release followed by the candidate. Both columns include towns
with zero workers. These are means over 16 maps at each limit.

| Limit | Minute | Land workers | Army | Strength, thousands | Food credits | Iron delivered | Gold delivered |
| ---: | ---: | --- | --- | --- | --- | --- | --- |
| 400 | 90 | 134 → 146 | 46 → 46 | 134 → 154 | 19,742 → 19,593 | 7,451 → 7,527 | 6,673 → 6,593 |
| 400 | 120 | 135 → 158 | 57 → 66 | 325 → 507 | 32,432 → 32,976 | 11,764 → 11,913 | 11,216 → 11,298 |
| 400 | 150 | 124 → 139 | 60 → 62 | 676 → 1,247 | 45,481 → 47,472 | 16,307 → 16,979 | 15,981 → 16,967 |
| 600 | 90 | 154 → 150 | 56 → 51 | 192 → 188 | 19,880 → 19,703 | 7,417 → 7,463 | 6,592 → 6,485 |
| 600 | 120 | 166 → 169 | 62 → 59 | 391 → 373 | 34,197 → 33,914 | 11,755 → 11,758 | 11,345 → 11,158 |
| 600 | 150 | 146 → 150 | 64 → 66 | 1,549 → 1,288 | 47,814 → 48,549 | 16,715 → 16,540 | 16,516 → 16,520 |

#### Employment and safety at minute 150

| Limit | Measure | Farm release | Candidate | Mean change | Median | Up / same / down | Sign p | 95% interval for mean |
| ---: | --- | ---: | ---: | ---: | ---: | --- | ---: | --- |
| 400 | Land workers | 123.7 | 139.3 | +15.6 | +25 | 12 / 0 / 4 | 0.077 | −4.6 to +32.2 |
| 400 | Used | 91,919 | 97,667 | +5,748 | +1,521 | 12 / 0 / 4 | 0.077 | +1,753 to +10,370 |
| 400 | Citizens killed | 118.2 | 117.6 | −0.6 | −11 | 7 / 0 / 9 | 0.804 | −17.7 to +21.2 |
| 400 | At mines | 59.0 | 53.0 | −6.0 | −1.5 | 8 / 0 / 8 | 1 | −14.7 to +2.5 |
| 600 | Land workers | 145.6 | 150.3 | +4.7 | 0 | 7 / 3 / 6 | 1 | −8.2 to +17.8 |
| 600 | Used | 98,048 | 98,396 | +348 | +93 | 8 / 2 / 6 | 0.791 | −1,950 to +2,636 |
| 600 | Citizens killed | 120.5 | 108.7 | −11.8 | −12.5 | 2 / 2 / 12 | 0.013 | −20.0 to −3.3 |
| 600 | At mines | 54.2 | 45.2 | −9.0 | −9 | 3 / 2 / 11 | 0.057 | −14.7 to −3.8 |

At 400 the increase in used resources was 6.3%. Nonwood supplied
3,492 of the gain. Removing one map at a time left +4,322 to
+6,489. At 600 the 348 increase came entirely from wood. The
difference between the effects at the two limits was +5,400, median
+4,132, up on 11 maps and down on five, sign p = 0.210, bootstrap
interval +386 to +10,665. The direction is plausible but uncertain.
At 600 the main benefit was safety. Removing one map at a time left
10.2 to 14.3 fewer citizen deaths.

#### Land and sea

Total strength rose 84.5% at 400 but fell 16.8% at 600. The median
changes were +88,638 and −20,826. On 52414 and 52407 alone the
candidate at 600 was down 4.54 million in total strength, more than
the 4.18 million gap across all maps. On both maps its armed land
force was stronger.

The [military and fishing records](results/classic_pace_crew_forces.csv)
use the latest shared AI observation within 61 seconds before the
census. The game census includes ships, aircraft and support. The
AI view counts armed land units and heroes. The two timestamps are
different. Subtracting the two measures would give an unreliable
estimate of naval strength. On 52409 at 600 the candidate had no army
and no recent AI view at minute 150. Keep the zero census. Omit the
pair only from that land comparison.

* At 400 mean armed land strength rose 13.1%, from 599,829 to
  678,124, split eight each way with a median change of −5,634.
* At 600 it rose 1.8% across 15 pairs, from 718,456 to 731,373.
  Nine rose, two were unchanged and four fell. The median was +43,137.
* Of the 32 candidate towns, 30 had at least 32 worked plots at
  minute 120 but only seven had ten boats. By minute 150 only two
  still had ten. Boat losses averaged 18.3 at 400 and 22.9 at 600.
* By minute 90 upgraded drop-offs handled 93% of delivered iron by
  value in games with the player's civilization and only 11% with
  the premades. The groups use different maps. Test promotion with
  regular citizens on each premade's own map.

### Decision

Adopt the larger job ceiling, live research check and guard change.
The higher ceiling helped the smaller towns use their income, and
the larger towns lost fewer citizens. This comparison establishes
neither a win advantage nor parity with the human economy. Watch
the wide spread in military outcomes. Next, try securing another
iron deposit before staffing it, advancing working mine settlements
without Expansionism, and paying for productive upgrades sooner.
The loss of fishing boats remains unresolved.
