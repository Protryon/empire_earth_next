# Game seven • control of the mines

Yellow was 47 seconds behind Blue at Bronze and 18.1 minutes behind at Dark.
A shortage of metals and stone was already visible before the decisive engagement.
From minute 68 to 100 Yellow brought in slightly *more* in total than Blue. At 100,
Yellow had 8,109 food and 7,153 wood in store, with just 10 stone, 85 gold and
390 iron. Blue had 22 towers to Yellow's 8.

| Seat | Metal miners at 100 | Mean gold / iron crew | Mean wood / stone crew | Total deliveries | Gold + iron | Net spend | Net metal spend |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Blue, human | 66 | 21.36 / 29.09 | 28.98 / 15.05 | 39,701 | 14,060 | 34,630 | 12,096 |
| Red, Classic | 19 | 16.89 / 22.48 | 19.31 / 5.41 | 20,707 | 9,158 | 14,606 | 4,418 |
| Yellow, Classic | 30 | 12.66 / 17.14 | 58.63 / 1.48 | 40,830 | 7,923 | 27,197 | 9,452 |

Deliveries per assigned miner per minute were close for Blue and Yellow. Gold was
8.70 vs 8.35 and iron 8.71 vs 8.28. Giving Yellow Blue's miner counts at Yellow's own
rates would account for about 5,500 of the 6,137 metal gap. That's a scale estimate.
It assumes enough safe sites and says nothing about the cost of securing them.

## How the border moved

* Yellow ordered a gold drop at (60,99) at 22.5 and an iron drop at (55,93) at 42.2.
  Both were beyond the old 25-tile home radius. Blue destroyed Yellow's Town Center
  at (60,100) at 46.8 and Settlement at (56,93) at 69.8. The loss trace shows no tower
  falling alongside either. The player reported undefended settlements.
* Blue put a line of towers at (64,105), (67,102) and (70,99) at 66.5–66.7. At 71.5
  Yellow marked (70,99) as a threat to gold at (77,102). Six assigned miners fell
  to zero. Iron at (84,92) was flagged at 79.1 and restaffed soon after.
* Yellow dispatched 14 raiders elsewhere at 79.1. At 80.9 its siege group left with
  two Catapults and ten escorts, fired on the line and lost both guns to Phalanxes
  at 82.7 and 83.2. Blue rebuilt (70,99) at 88.2 and sent miners to (60,99) at 94.9.
  An accepted order alone cannot establish which shots hit or which buildings finished.
* Red's first 14-unit detachment attacked a stone miner at 33.4 and turned back
  2.1 seconds later. Its local strength estimate was 15,150 against 50,000.
  Another 19-unit group also pulled back at 36.3. The log supports the short visits
  without identifying a single cause of the enemy advantage.

## Spending and combat

Yellow bought eight Horsemen and eight War Elephants through one Stable in
7.2 seconds around minute 75. That committed 1,120 gold and 1,440 food. Yellow
requested Dark at 78.9 and paid at 95.8 with three gold left. At 102.1 it requested
Middle holding just 13 gold and 17 iron. It never made that purchase.

Yellow's army went from 76 at 104.5 to 26 at 106. Between 102 and 114 Blue
killed 154 Yellow military units, 99 with Pikemen, 32 with Trebuchets and 23
with towers. Yellow lost 81 Phalanxes, 32 Vikings and 18 Simple Bowmen among
them. Refill orders included 46 Phalanxes, 18 Simple Bowmen, eight Cataphracts
and one Catapult. There were two cavalry responses to Trebuchets around 105.2.
Those orders alone establish neither a kill nor the counter table's contribution.

## How to read the data

[Epochs](results/classic_pace_seven_ages.csv) ·
[Half-minute observations at selected times](results/classic_pace_seven_checks.csv) ·
[Resource windows](results/classic_pace_seven_windows.csv)

`player` is the recorded three-way Continental game, seed 282744161, Standard High.
Seats 1, 2 and 3 are Blue, Red and Yellow. The player reports a win. The last sample
was at 139.5 without a final outcome record. The game log contains no exact revision.
The raw playtest and chat stay private.

`prior` is a diagnostic rematch with Classic in all seats on the same map and
opening upgrades, using the 5303cb261f policy. We matched opening stocks and
the AI starting site lists. The third seat received the Assyrian bonuses through
a replacement civilization slot. Blue played independently, reaching Bronze at
104.1. Yellow had 47 metal miners by minute 100 and made Middle at 86.5. Both
Red and Yellow reached Industrial by 135. This checks what the map allows.
Changes in opposition and pressure preclude using it to estimate a win rate.

To inspect a private recording locally, run
`python3 -IB tools/game_log.py LOG --workforce 68 100 --every 10 --attacks --citizen-losses`.
The tables use cumulative collection deltas including drop-off bonuses. The
`other` column is additional stock credits, including refunds. Net spend is
deliveries less the change in stock, so canceled orders do not inflate it.
Assigned gatherers are time-weighted between samples. The 68–100 window
excludes the preceding interval and includes the sample ending at 100.

Next tests should measure whether affordable towers secure worked outposts
before the first raid, whether threatened forward sites earn additional support
or an army, and whether a recovery force can hold the ground after it fires.
Count deliveries, idle towers, lost builders, mine staffing and home defense
alongside outcomes. Keep the first check separate from other spending changes.
