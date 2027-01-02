# Game 9 on Large Islands

Blue played a four-seat Medium map, seed 833845691, with High starting
resources. The [advance times](results/classic_pace_nine_ages.csv)
separate deciding to save, paying for the research and arriving in the
age. Timestamps are game milliseconds. The log has no build hash.

| Seat | Stone | Copper | Bronze | Dark | Middle | Renaissance |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Blue | 16:57 | 40:01 | 62:44 | 75:08 | 90:14 | 103:46 |
| Red | 23:24 | – | – | – | – | – |
| Yellow | 18:45 | 39:49 | 61:18 | 81:59 | 101:58 | – |
| Purple | 23:39 | 49:48 | 70:31 | 100:00 | 121:04 | 146:48 |

## The second island

Blue had 34 land workers and three fishing boats at minute 20. Purple
had 21 land workers and no boats. The sample includes fishing boats in
the civilian count. Army includes warships. The
[checkpoints](results/classic_pace_nine_checks.csv) separate the two
kinds of workers. Metal is cumulative gold plus iron gathered. Metal
used adds starting stock and subtracts remaining stock.

Both players built up to 18 gold and 18 iron miners. Between minutes
60 and 70 Blue gathered 2,945 metal against Purple's 2,070. Blue had
Expansionism, could build town centers directly and ordered both Bronze
mining tools at minute 63. Purple never ordered them or their Middle
successors. The [rates](results/classic_pace_nine_rates.csv) use the
last sampled job counts between observations. They include travel,
drop-off bonuses and time spent away from the mine.

After the Stone raid Blue gave gather orders on five of Red's deposits
between 71 and 88 minutes, first on 274, then 378, 377, 379 and 273.
Purple's supply reports only showed the six home deposits and no
worker ferry started. At 90 minutes Purple had 71 army units to Blue's
51 and 10,917 metal gathered to Blue's 19,551. At 120 minutes the
mining crews were 36 to 66 and the metal totals were 18,549 to
39,349. Purple had 7,863 food, 7,188 wood, five gold and six iron in
stock. Buying tools can narrow the income gap. The larger opportunity
is taking and holding another source of metal.

## Pay for staffed crews

`9c54189fa6` lets Standard Prehistoric island starts use the existing
crew research budget. The same crew, tech, producer, home alert and
payment checks apply. A later job-count policy already covered these
towns, but the research policy still excluded them.

In the [PGO rematches](results/classic_pace_nine_rematches.csv) every
seat ran Classic. Blue had the player's bonuses. The first pair used
Babylon's bonuses for Purple and Red, which the runner assigned the
same civilization. Red had Byzantine Rome in the playtest. The second
pair left both on Carthage. The two sides of each comparison shared
the lobby and civilization upgrades. The human raid was absent.

| Purple | Dark | Middle | Renaissance | Metal at 150 | Army at 150 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Babylon before | 97.0 | 117.9 | 140.0 | 25,944 | 56 |
| Babylon with crew research | 91.1 | 112.3 | 131.3 | 31,055 | 96 |
| Carthage before | 85.1 | 106.4 | 127.3 | 30,364 | 101 |
| Carthage with crew research | 84.7 | 105.4 | 128.5 | 34,302 | 169 |

On [four other maps](results/classic_pace_nine_tools.csv) with nine
seats, metal at 120 rose from 161,506 to 170,636 (+5.7%). Six seats
gained and the median seat added 1,341. The four map totals all rose.
Net metal used rose from 149,446 to 160,952. Two seats advanced an
extra age, two fell behind by one. Army went from 865 to 953 while
food fell 1.8%. These are small development runs with both sides
changed, useful for detecting a missed purchase. They cannot establish
win rate. The games used Small Islands on Small High (67004 and 67022),
Small Low (67024) and Medium High with three Hard players (67026).

## A landing while saving for Renaissance

Yellow went from 62 army units at minute 110 to three at 115. It still
had 1,328 gold and 1,395 iron and was saving for Renaissance. Five
minutes later it still had three, with 113 woodcutters and 15,503 wood.
The reserve blocked 102 attempts on gold and 34 on iron in the minute
120 report. Repeat attempts can refer to the same purchase.

`bc69ea95a7` extends the mainland emergency rules to the same islands.
An outmatched town under attack can fund a replacement from its
advance reserve, use an available alternative and replace a lost
barracks. It checks the existing guard, production and local threat
before committing. A regression uses Yellow's budget and checks that a
queued guard, adequate defense or a quiet home suppresses the emergency.
The log establishes the missed response. A scripted budget test cannot
say whether Yellow could have held that landing.

## Other contacts

Blue killed 155 AI fishing boats. Towers got 92, ships 62 and a grenadier
one. Red lost 22 to Blue, Yellow 64 and Purple 69. Orders to the same
schools recurred. The last explicit order may precede an automatic job
change. For tests, count catch and working time as well as losses.

Two Bronze frigates alternated movement and attack around Blue's
Middle galleys and died on move orders at minute 94. Later, 126 Yellow
citizens died to Blue's musketeers and 245 Purple citizens to strafing
fighters. These call for different responses from a town losing its
army. [Warship rally and movement sound](../progress/game-9-ships.md)
covers the separate engine issues.
