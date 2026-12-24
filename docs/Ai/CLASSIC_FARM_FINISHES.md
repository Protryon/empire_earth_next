# Can a pause in farm construction save the town?

On the third playtest map the [first warning](CLASSIC_FARM_RETURNS.md)
reduced repeated losses en route to unfinished farms. By
minute 150 neither side had won in any of the twelve
comparisons. With five hours to play the pause sometimes
kept a town alive, but it won **none** of those games.
Keep the ordinary rule while looking for a defense that
can actually reclaim the site.

## Extend every draw

Use seed 1323416794, P2 and zero, one, five and ten extra
random draws at Copper. The trial stops new building
assignments around a farm for two minutes after a
dispatched worker dies with a killer while the farm
is unfinished. Compare ordinary research with and without
the pause, then do the same with the early mining request
on both sides of the comparison. The opponent always
plays ordinary Classic. The [longer games](results/classic_roll_farm_finish_games.csv)
matched all 253,056 checksums and 1,685,570 events
through the first 150 minutes. They extend the original
games and add no independent maps.

| Budget and research | Losses out of four, ordinary → pause | Mean extra minutes | Median extra minutes |
| --- | ---: | ---: | ---: |
| Low, ordinary | 4 → 4 | +10.28 | +9.56 |
| High, ordinary | 3 → 2 | +15.54 | +19.65 |
| High, mining | 3 → 3 | +18.37 | +13.30 |

Subtract the control time from the trial time on each
draw, counting games still running at minute 300 only
through that limit. All non-losses in the table were
still running. The extra minutes describe observed play.
An unfinished game could still be unwinnable.

* On High with ordinary research and five extra draws,
  a loss at minute 237 became a town with 96 workers and
  80 troops at minute 300. On one extra draw the same
  rule lost 41 minutes earlier.
* With mining and zero extra draws a loss at minute
  213 became an Industrial town with 71 workers and
  59 troops. Its opponent had 155 workers and 54 troops.
  On five extra draws the pause lost at minute 285.
  The control held out until the cap with no workers
  and six troops.

## How often is this happening elsewhere?

In the [independent search](CLASSIC_ROLL_DEVELOPMENT.md#find-an-independent-case-of-repeated-dispatches)
the ordinary AI played another 16 High maps, seeds
1323416799–1323416814, twice each in P2. Keep every
[opening](results/classic_roll_farm_finish_search.csv).
Count a [linked death](results/classic_roll_farm_finish_trips.csv)
only with the [strict order and site evidence](CLASSIC_PLOT_RISK.md).
A repeat needs a previous such death nearby in the
two minutes before dispatch.

| Extra draws | Games | All citizen deaths | Linked deaths | Repeats |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 16 | 1,312 | 15 | 2 |
| 5 | 16 | 1,541 | 9 | 0 |

Seeds 1323416800 and 1323416804 each had one repeat.
No map met the planned threshold of two across its
two draws. This ended the screen without running either
pause on a selected subset. These counts leave open other
ways to lose citizens at farms, including attacks after
the field is finished.

## Reproduction

Use the [pinned setup](CLASSIC_MINING_REPLAY.md#reproduction)
through the definition of `game` in a fresh directory,
with the [guided binary](CLASSIC_GUIDED_BUILDS.md) for
`7284b8dc55`. Run from the repository root. This repeats
the 24 short games for the prefix checks as well as the
24 long games and 32 new openings.

```bash
# Load the same arms and duel function as the shorter test.
source <(sed -n '/^arm() {/,/^compare() {/p' docs/Ai/CLASSIC_FARM_RETURNS.md | sed '$d')
for off in 00 05;do
    for n in {1323416799..1323416814}; do
        duel hamlets_fresh "rnghome$off" "$n" 9000
    done
done
for bank in budget terraces; do
    tags=(home fallow)
    if [[ $bank == terraces ]];then tags+=(mining fallowm);fi
    for tag in "${tags[@]}";do
        for off in 00 01 05 10; do
            duel "$bank" "rng$tag$off" 1323416794 9000
            duel "${bank}_long" "rng$tag$off" 1323416794 18000
        done
    done
done
python3 -I - "$p" "$work/hamlets_fresh" "$work/newTowns" <<'PY'
import sys
from pathlib import Path
p,bank,out=map(Path,sys.argv[1:])
sys.path.insert(0,str(p))
import copper_plot_risk as risk
trips=[]
rows=[]
for n in range(1323416799,1323416815):
 for i in (0,5):
  row,links=risk.game(bank,n,2,i,'home')
  rows.append(row)
  trips.extend(links)
out.mkdir(exist_ok=True)
risk.victims.panel.write(out/'risk.csv',rows)
risk.victims.panel.write(out/'trips.csv',trips,['seed','seat','offset','policy','worker','sent','death'])
print('Screened',len(rows),len(trips),sum(t['repeat'] for t in trips))
print('Selected', [n for n in risk.rank(rows) if sum(r['repeats'] for r in rows if r['seed']==n)>=2][:4])
PY
python3 -I - "$p" "$work" <<'PY'
import csv,sys
from pathlib import Path
p,work=map(Path,sys.argv[1:])
sys.path.insert(0,str(p))
import copper_panel as panel
banks={"play_low":"budget","play_high":"terraces","play_mining":"terraces"}
games=[]
with Path("docs/Ai/results/classic_roll_farm_return_games.csv").open() as f:
    for r in csv.DictReader(f):
        name=r["panel"]
        if name not in banks or r["trial"] not in ("fallow","fallowm"):
            continue
        game=panel.outcomes.extend(work/banks[name], work/(banks[name]+"_long"), r)
        games.append(dict(panel=name,epoch=r["epoch"])|game)
assert len(games)==24 and len({(g["panel"],g["policy"],g["offset"]) for g in games})==24
assert all(int(r["end_ms"])>=9000000 and int(r["final_ms"])>int(r["end_ms"]) for r in games)
(work/"playEnds").mkdir(exist_ok=True)
panel.write(work/"playEnds/games.csv",games)
print("Verified",sum(int(g["verified_ticks"]) for g in games),
      "ticks and",sum(int(g["verified_events"]) for g in games),"events")
PY
cmp "$work/newTowns/risk.csv" docs/Ai/results/classic_roll_farm_finish_search.csv
cmp "$work/newTowns/trips.csv" docs/Ai/results/classic_roll_farm_finish_trips.csv
cmp "$work/playEnds/games.csv" docs/Ai/results/classic_roll_farm_finish_games.csv
```
