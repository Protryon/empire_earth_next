# When to use the second dock

After [game eight](CLASSIC_GAME_8.md), fishing losses on Blue's
shore were especially variable. In the [replays with Classic
as Blue](CLASSIC_FOOD_SEARCH.md), the worst case cost 52 boats.
A nearby hostile warship might be a reason to change the launch
site, to stop producing fishers or to pay for a naval response.
These are separate choices.

## Test of stopping orders and changing docks

On seeds 63701–63724, from Prehistoric with paired Low and High
resources, compare `5aed4ddf30` with a version that filters the
eligible docks. From Stone through Bronze, remove docks with a
visible armed enemy ship within 14 tiles before sorting production
queues. Leave the order unpaid if no dock remains. Keep warship
production and other ages unchanged. The trial was `c89abd27c2`.
Use one mirror of the previous policy, then replace each seat
separately against it on the same PGO simulator. All 72 games
ran without errors or setup drift. All 48 matched seats made
it to 90 minutes.

Twenty-seven seats matched throughout. For the other 21,
the first different command came on the same tick as the
report about the docks. Separate them by whether the town
could still buy the boat. This split is exploratory.

| At minute 90 | Seats | Boats ordered | Boats sunk | Sunk before delivering | Food from boats | Land workers |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| No alternate launch | 14 | 340 → 349 | 161 → 183 | 23 → 36 | 81,325 → 71,747 | 2,153 → 2,074 |
| Could change docks | 7 | 205 → 219 | 82 → 76 | 13 → 9 | 49,382 → 52,160 | 1,117 → 1,172 |
| All | 48 | 1,020 → 1,043 | 387 → 403 | 50 → 59 | 286,890 → 280,090 | 8,182 → 8,158 |

In the first five minutes after the choice, the 14 towns
without another dock paid for 48 boats instead of 61. Within
20 minutes they had paid for 136 instead of 130 and lost 106
instead of 70. A delay leaves the fishing request outstanding.
Production can catch up in the same area while the danger
persists. These losses count the player's entire fishing fleet.

### Whole games

| Cutoff | Wins | Losses | Open | Mean change | Median |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 150 | 3 | 4 | 41 | −2.1 points | 0 |
| 210 | 14 | 12 | 22 | +4.2 points | 0 |
| 300 | 20 | 20 | 8 | 0 | 0 |

Four maps improved, three worsened and 17 tied at the last
cutoff. The interval for the mean change was −12.5 to +12.5
points. Dropping any one map gave −2.2 to +4.4 points. At
common time the map means were −8 workers, −1 army, +20 land
worker combat deaths, −1,013 resources used, −1,067 metal,
−53 military exchange and +56 for exchange adjusted for use.
The medians for those measures were zero. Keep normal launches
when there is only one dock or all docks are threatened.

[Games](results/classic_pace_docks_games.csv) ·
[Results](results/classic_pace_docks_result.csv) ·
[Map scores](results/classic_pace_docks_maps.csv) ·
[Estimates](results/classic_pace_docks_effect.csv) ·
[Paired seats](results/classic_pace_docks_seats.csv) ·
[Common samples](results/classic_pace_docks_samples.csv) ·
[Open games](results/classic_pace_docks_open.csv) ·
[First changes](results/classic_pace_docks_change.csv)

[Prefixes](results/classic_pace_docks_trace.csv) ·
[First dock decisions](results/classic_pace_docks_first.csv) ·
[Fleet totals](results/classic_pace_docks_harbor.csv) ·
[Paid boats](results/classic_pace_docks_payments.csv) ·
[Losses and previous deliveries](results/classic_pace_docks_victims.csv)
