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

Yellow reported an open gold job in only two of 62 checks over those
32 minutes. At 99.5 its two working sites were full and enemy influence
blocked every other listed gold deposit. One site was omitted.
See [the supply reports and the matched duels](CLASSIC_MINE_CONTROL.md#was-the-town-leaving-mines-empty).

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

Yellow [bought eight Horsemen and eight War Elephants](CLASSIC_PAID_TRAINING.md) through one Stable in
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

## Reconstructing the forward tower orders

The old human trace gives the three sites, the order times and the
five builders. It omits the queue flags, some training recipients and
some farm assignments. To check whether a tower could protect the approaches
in time, run the same private Blue script against two Classic seats
on that map. Use preceding selections to infer training recipients,
reassign missing unit handles, restore farm jobs after a Granary
finishes and send idle workers to known deposits. Issue the early
21-Spearman raid, then the three forward towers at 66.51, 66.57 and
66.66, assuming the last two were queued. Each run accepted all three orders.

| Policy for Red and Yellow | Hits by Blue's three towers through 84 | Blue builders killed by Yellow towers at 66.5–67.2 | Yellow metal by 80 | Yellow age at 80 |
| --- | --- | ---: | ---: | --- |
| Prior placement | 9, 14, 5 | 0 | 10,711 | Bronze |
| [Guard the worked mine](CLASSIC_OUTPOST_TOWERS.md) | 0, 0, 0 | 5 | 14,555 | Dark |
| Worked mine and experimental formed attacks | 0, 0, 0 | 5 | 15,656 | Dark |

With the worked-mine rule the five deaths occurred at (50,88)
through (52,92), before the builders reached the first tower site.
The attackers were Yellow's Bronze towers. A completed defense can
stop a land claim on the approach even if a new building order is
legal. The [samples and hits](results/classic_pace_seven_forts.csv)
compare the policies at `5303cb261f`, `1f3e78d6bf` and `58ea267b62`.
Hits use the exact three building IDs from the accepted orders.
The last policy includes the spare squad experiment.

This is a mechanism check. Blue used earlier tower models, played a
weaker economy and reacted differently to damage. At minute 80 the
three Blue armies had 27, one and zero soldiers. The human had
already reached Dark. These observations do not estimate a rematch
result or isolate a causal advantage of 3,844 metal.

### What kept the walls out

In the original match Red and Yellow logged 17 and 18 route surveys
and neither issued a wall. The log recorded three unguarded holds
for Red and 27 for Yellow. These are reports, not distinct sites.
In a separate 115-minute run with the worked-mine rule, 469 of
Yellow's 587 surveyed lines ran too close to a building. Of the 40
lines checked for payment and access, 32 were unsafe, five too short
for a gate, one short of stone and two passed. One gate opened at
(48,89) at 92.8. Red started one line and abandoned the exposed work.

Counting an existing tower's weapon as cover for every tile in range
kept those orders unchanged. Trying 12, 20 and 30 tile widths closer
to town first added one Yellow line at 108. It was abandoned under
fire at 109.6. Keep both experimental. A better test is whether a
guarded route closes before an enemy reaches the miners, how much
stone it consumes and whether a gate lets the crew keep working.

### Requested and departing soldiers

[The land order trace](CLASSIC_COLUMN_READINESS.md#checking-a-playtest)
shows four regular attack requests from each computer player. Red
marched twice with a combined 22 soldier appearances, Yellow four
times with 62. Count raids and other missions separately.

### Repeating the three forward orders with the second tower rule

With `c6a24df36b` the same Blue script got all three orders accepted.
Yellow's towers killed the five builders between minutes 66.5 and 67.2.
The foundations at (64,105), (67,102) and (70,99) fell unfinished at
73.57, 66.59 and 73.39. At 80 Yellow had collected 13,704 metal and
was in Bronze. At 100 Yellow had 56 assigned miners and 15 towers.
Blue's script stalled at Copper, so compare the opening and the
construction response only. The script cannot stand in for a human
who can change the attack after losing those builders.

[New tower traces](CLASSIC_TOWER_HISTORY.md) make it possible to
follow upgraded guards in future playtests.

## Red's two distant universities

At 111.16 minutes Red ordered a University at (58,59). Red still
had its first one near home. At 115.43 Red ordered another three
tiles away at (58,56). Both new sites were 42 tiles from home.
Both had one hit point when Red lost them at 139.85. Their list
prices add up to 350 wood and 100 stone. The base conversion
protection extends eight tiles. See
[the University template](../../data/db/dbobjects.csv),
[its effect](../../data/db/dbareaeffect.csv) and
[the listed building costs](../../data/db/dbtechtree.csv).

Blue's Bronze towers killed all three citizens whose last known
orders before contact were to build or finish the first of those
two foundations. They died along the same approach on row 55.

| Worker | Order | Minute | Death at | Minute |
| --- | --- | ---: | --- | ---: |
| 33556776 | Build | 111.16 | (77,55) | 112.37 |
| 33556994 | Repair | 116.08 | (76,55) | 117.36 |
| 33556843 | Repair | 116.60 | (75,55) | 117.88 |

To find similar jobs in a playtest, use the
[worker order report](../../tools/classic_ai/worker_orders.py).
For this example, look for building 33556808 in `foundations`.

```sh
python3 tools/classic_ai/worker_orders.py ~/game-7.log --player 2 --foundations
```

The report sorts by the number of accepted build and repair commands
for the original ID. A group counts as one order. An explicit builder
recall needs a matching move or stop and an identified prior building
order. A death needs a known job before first contact. A later move can
still save the builder or change the fight. An unlisted group order
can leave gaps in the history. Use `--per-death` to check individual
cases. A missing loss record leaves completion and position unknown.
A building that fell at one hit point may also have taken damage.
Keep the deletion receipt separate from enemy action.

In the foundation report, `id` and `class_id` identify the initial
build. `last_id` follows all explicit `tower.swap` links for that
player and `upgrades` counts the links. Repairs, recalls and deaths
follow the same chain even if a callback arrives after a command.
The final loss and deletion can be under a later ID. A rebuild on
the same tile starts a new row. Without a logged link, no connection
is inferred from the position. Individual order records keep the
ID used on the command.

This playtest predates the upgrade trace. Rereading it still
identifies Red's tower at (63,68) as 33556650, with 26 orders and
19 linked deaths. Nine of those citizens died to guard towers.
On later map 56722, player 1 ordered tower 16784454. It became
16786090 before the AI released the untouched site at (57,18).
The final repair and removal now appear under the original order.
