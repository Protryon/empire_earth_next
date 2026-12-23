# A hospital within reach of the town guard

Classic's [guard routine](CLASSIC_GUARD_CARE.md) sends injured
defenders to a completed hospital within twelve tiles of town
when the area is quiet. The construction planner preferred
resource centers in order of their distance to town. It could
put every hospital outside that search. The unit count includes
workers, so a large economy could keep several hospitals under
construction even when the guard could reach none.

## Was the extra construction helping?

The [matched Low comparison](results/classic_pressure_sunward.csv)
covers 32 seats through the earlier cutoff of the two versions.
Current Classic ordered 214 distinct hospitals in 31 seats. Its
86 explicit guard visits went to nine hospitals in eight seats.
Of 67 completed hospitals lost after an enemy hit, 65 were at
least 13 tiles from town when destroyed. All 27 unfinished losses
were also that far away. None of the 67 completed losses came
within two minutes of the build receipt. Distance at destruction
may differ from distance at the start. A hospital can also heal
units passing near it without generating a guard order.

The version in the [third playtest](CLASSIC_GAME3_REMATCH.md)
started 197 hospitals in 30 seats. It lost 27 completed hospitals
and 37 unfinished sites to the opponent. It predates the visit
routine. A zero in its visit column only tells us there were no
orders from that routine.

## Six towns under pressure

We chose six seats with frequent losses and a first start after the minute-60 save, using
one seat per map. We stopped at minute 120. The [placement
observer](results/classic_pressure_wardfirst.csv) recorded the site
and matched the saved control ticks in all six games. Only two
of 51 starts were within twelve tiles. Looking around the town
first with the usual one-tile clearance changed
[none of the six positions](results/classic_pressure_wardbrief.csv).

A hospital costs 250 wood and 100 stone at list price. A build
receipt records an accepted foundation order, not a completed
building or necessarily the final cost after cancellations.

| Order policy | Starts | In range | No enemy last hit on removal | Lost completed / sites to enemy | Visits | Ended healthy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Existing | 51 | 2 | 0 | 19 / 11 | 6 | 0 |
| Try home with usual clearance | 51 | 2 | 0 | 19 / 11 | 6 | 0 |
| Accept a tight site by its anchor | 72 | 48 | 43 | 5 / 2 | 23 | 11 |
| One hospital, existing search | 9 | 1 | 0 | 2 / 2 | 0 | 0 |
| Two hospitals, existing search | 22 | 1 | 0 | 7 / 5 | 2 | 0 |
| Check the whole footprint | 44 | 6 | 0 | 14 / 5 | 30 | 15 |
| Check footprint, one hospital | 7 | 6 | 0 | 1 / 0 | 34 | 11 |

The [tight search](results/classic_pressure_wardalt.csv) exposed the
[same problem as Settlements](CLASSIC_FOUNDATIONS.md). On
1153 the AI repeatedly ordered a hospital at (18, 53). The first
site disappeared 114 ms later without an enemy hit. All 21 starts
in that town disappeared. The correction checks the other tiles
under the hospital with `drop_footprint_fits`. The
[replayed sites](results/classic_pressure_wardfit.csv) include (17, 52)
instead. All 43 removals without an enemy last hit disappeared in
these windows.

The new search requires a center with a drop site, Copper or later
in a regular game, a known town and no hospital or hospital
foundation within twelve tiles. First it tries a safe site with
a margin. If needed it tries one candidate per square ring from
five to eleven, rejects points outside the circular guard radius
and checks the footprint. The normal site budget still applies.
When no site qualifies it falls back to the original search. The
one-hospital test changes the population-based request maximum
in regular games. Deathmatch keeps the old search and counts.

| Matched change through 120 minutes | Citizen combat deaths | Soldiers lost | Workers | Army | Deposits | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Tight site by anchor | −18 | −123 | −9 | +36 | −12,901 | +7,600 |
| One hospital, existing search | −39 | −55 | +42 | +57 | +12,003 | −205 |
| Two hospitals, existing search | −8 | −117 | −49 | +12 | −16,080 | +4,005 |
| Check footprint | +19 | −83 | +8 | +59 | −12,321 | +3,525 |
| Check footprint, one hospital | −24 | −13 | +6 | −9 | −9,236 | −530 |

The [first comparisons](results/classic_pressure_wardchange.csv) and
[footprint replays](results/classic_pressure_wardclear.csv) show the
effects on the entire town. A different building can change
where the builder walks and what else can be funded. A change
in casualties cannot all be attributed to healing.

## Sixteen games starting in Prehistoric

We reused the [raid test controls](CLASSIC_RAID_EXITS.md#sixteen-prehistoric-starts)
on 1169–1184, changing one seat per map and keeping the opponent
at `a0f71d8ec4`. Both policies below omit the placement log. Each
game has a 150-minute limit. We take economic and military figures at
the earlier shared sample. All three versions
had the same outcomes. The designated side still lost
1177 and 1178. Fourteen games ran to the limit in each column.

| Across 16 seats | Current | Placement | Placement and limit of one |
| --- | ---: | ---: | ---: |
| Hospitals started | 110 | 105 | 14 |
| Lost completed / sites to enemy | 33 / 8 | 28 / 7 | 0 / 0 |
| Seats with guard orders | 2 | 11 | 12 |
| Guards sent at least once | 14 | 106 | 102 |
| Guard visits | 14 | 145 | 120 |
| Ended with higher HP | 12 | 113 | 92 |
| Ended at or above 90% HP | 12 | 68 | 65 |
| Seats with a healthy return | 2 | 10 | 12 |
| Total observed HP gained on live visits | 660 | 5,911 | 5,231 |
| Bronze by minute 90 | 13 | 13 | 13 |
| Reached Dark | 13 | 14 | 13 |
| Citizen combat deaths | 1,003 | 863 | 993 |
| Soldier deaths | 3,227 | 3,341 | 3,096 |
| Buildings lost | 623 | 549 | 691 |
| Workers left | 1,831 | 1,991 | 1,984 |
| Soldiers left | 660 | 658 | 788 |
| Enemy workers left | 2,059 | 2,190 | 2,120 |
| Enemy soldiers left | 827 | 741 | 991 |
| Deposited | 1,621,150 | 1,683,710 | 1,673,195 |
| Military exchange | −9,415 | −18,195 | −2,530 |
| Spent on construction | 278,489 | 280,711 | 256,120 |
| Spent on soldiers | 336,399 | 337,250 | 354,934 |
| Spent on ages | 344,788 | 349,804 | 376,468 |

Visits can include the same soldier several times. A healthy
return records health at the end of the order. The log does
not require the soldier to return to a particular position.
Other sources of healing and damage can occur during the trip.
Spending comes from the last matched periodic budget reports.

Placement alone changed ten games. Six of those had fewer
citizen deaths and eight deposited more. It also cost 114
additional soldiers. The limit of one changed fourteen games.
Eleven finished with more workers and nine lost fewer soldiers.
Only eight deposited more, and one map supplied 43,495 of the
52,045 net increase. Both opponents kept more workers than
before. We chose the limit of one for another test because
it kept 65 of 68 healthy visits while avoiding 91 starts.
The deposit and army figures need an independent comparison.

| Version | Town | Spending | Hospital orders | Guard visits |
| --- | --- | --- | --- | --- |
| `wardlive` | [Scores](results/classic_pressure_wardnear.csv) | [Costs](results/classic_pressure_wardnear_spend.csv) | [Starts](results/classic_pressure_wardnear_orders.csv) | [Visits](results/classic_pressure_wardnear_care.csv) |
| `wardsolo` | [Scores](results/classic_pressure_wardonly.csv) | [Costs](results/classic_pressure_wardonly_spend.csv) | [Starts](results/classic_pressure_wardonly_orders.csv) | [Visits](results/classic_pressure_wardonly_care.csv) |

## Reproduction

Use the [previous rematch](CLASSIC_GAME3_REMATCH.md#reproduction)
with its two Low score files and `earn` games, the
[raid controls](CLASSIC_RAID_EXITS.md#reproduction) in `march` and
[branch60](CLASSIC_TOWER_ASSAULTS.md#reproduction). Use the frozen
runner, release simulator `21cd0102dd`, prepared overlays and
readers at this revision. Run from the repository root in Bash.
File names below omit the `classic_pressure_` prefix.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
exe=$bin/ee-sim-21cd0102dd
export EE_AI_EXP=deposits,spending
group_base a0f71d8ec4
branch60 "$work/earn" wards 'wardmap towncare wardtight wardlimit wardpair wardfit wardhome' '1153 1 120' '1161 2 120' '1157 1 120' '1160 2 120' '1159 1 120' '1155 2 120'
for n in {1169..1184}; do
    seat=$((1+(n%4)/2))
    for tag in wardlive wardsolo; do
        play_pressure "$work/march" "$tag" "$n" "$seat" 9000
    done
done
d="$work/earn"
args=(--scores "$work/sunfirst.csv" "$d/selfplan" "$d/benchgame3"
      --scores "$work/sunopp.csv" "$d/selfplan" "$d/benchopp")
python3 -I "$p/hospital_orders.py" "${args[@]}" >"$work/sunward.csv"
d="$work/wards"
python3 -I - "$p" "$d"  >"$work/wardfirst.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import arrivals,territory_rows,game_log,window_pairs
import hospital_orders,building_pressure
rows=[]
for seed in [1153,1161,1157,1160,1159,1155]:
    for tag in ["wardmap","towncare"]:
        path=Path(sys.argv[2])/tag/str(seed)
        cfg,number,start,end=arrivals.source(path)
        seat=cfg["candidate_seat"]
        assert number==seed
        base=territory_rows.control_folder(cfg)
        for label,d in (("control",base),(tag,path)):
            log=game_log.path_lines(d/"game.log")
            if tag=="wardmap":
                ticks=(path/"ticks").read_bytes()
                assert ticks and (base/"ticks").read_bytes().startswith(ticks),seed
            counts=hospital_orders.count(log,seat,end,building_pressure.production_ids()[0])
            if label!="control" and True:
                assert counts["observed"]==counts["starts"],(seed,label)
            rows.append(dict(seed=seed,seat=seat,trial=tag,policy=label,end_ms=end,**counts))
window_pairs.write(sys.stdout,rows)
PY
out="$work/wardbrief"
args=()
for n in 1153 1161 1157 1160 1159 1155;do
    for t in wardmap towncare;do
        f="$work/wards/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
d="$work/wards"
python3 -I - "$p" "$d"  >"$work/wardalt.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import arrivals,territory_rows,game_log,window_pairs
import hospital_orders,building_pressure
rows=[]
for seed in [1153,1161,1157,1160,1159,1155]:
    for tag in ["wardtight","wardlimit","wardpair"]:
        path=Path(sys.argv[2])/tag/str(seed)
        cfg,number,start,end=arrivals.source(path)
        seat=cfg["candidate_seat"]
        assert number==seed
        base=territory_rows.control_folder(cfg)
        for label,d in (("control",base),(tag,path)):
            log=game_log.path_lines(d/"game.log")
            if tag=="wardmap":
                ticks=(path/"ticks").read_bytes()
                assert ticks and (base/"ticks").read_bytes().startswith(ticks),seed
            counts=hospital_orders.count(log,seat,end,building_pressure.production_ids()[0])
            if label!="control" and True:
                assert counts["observed"]==counts["starts"],(seed,label)
            rows.append(dict(seed=seed,seat=seat,trial=tag,policy=label,end_ms=end,**counts))
window_pairs.write(sys.stdout,rows)
PY
out="$work/wardchange"
args=()
for n in 1153 1161 1157 1160 1159 1155;do
    for t in wardtight wardlimit wardpair;do
        f="$work/wards/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
d="$work/wards"
python3 -I - "$p" "$d"  >"$work/wardfit.csv" <<'PY'
from pathlib import Path
import sys
sys.path.insert(0,sys.argv[1])
import arrivals,territory_rows,game_log,window_pairs
import hospital_orders,building_pressure
rows=[]
for seed in [1153,1161,1157,1160,1159,1155]:
    for tag in ["wardfit","wardhome"]:
        path=Path(sys.argv[2])/tag/str(seed)
        cfg,number,start,end=arrivals.source(path)
        seat=cfg["candidate_seat"]
        assert number==seed
        base=territory_rows.control_folder(cfg)
        for label,d in (("control",base),(tag,path)):
            log=game_log.path_lines(d/"game.log")
            if tag=="wardmap":
                ticks=(path/"ticks").read_bytes()
                assert ticks and (base/"ticks").read_bytes().startswith(ticks),seed
            counts=hospital_orders.count(log,seat,end,building_pressure.production_ids()[0])
            if label!="control" and True:
                assert counts["observed"]==counts["starts"],(seed,label)
            rows.append(dict(seed=seed,seat=seat,trial=tag,policy=label,end_ms=end,**counts))
window_pairs.write(sys.stdout,rows)
PY
out="$work/wardclear"
args=()
for n in 1153 1161 1157 1160 1159 1155;do
    for t in wardfit wardhome;do
        f="$work/wards/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/wardnear"
positions=()
for n in 1169 1170 1171 1172 1173 1174 1175 1176 1177 1178 1179 1180 1181 1182 1183 1184; do positions+=(--pair "$work/march/selfplan/$n" "$work/march/wardlive/$n");done
args=(--label wardlive --module build.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/hospital_orders.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/wardlive" >"${out}_orders.csv"
python3 -I "$p/guard_care.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/wardlive" >"${out}_care.csv"
out="$work/wardonly"
positions=()
for n in 1169 1170 1171 1172 1173 1174 1175 1176 1177 1178 1179 1180 1181 1182 1183 1184; do positions+=(--pair "$work/march/selfplan/$n" "$work/march/wardsolo/$n");done
args=(--label wardsolo --module build.lua --module civ.lua "${positions[@]}")
python3 -I "$p/granary_pairs.py" --balances "${args[@]}" --positions "$out.csv"
python3 -I "$p/matched_spending.py" "${args[@]}" >"${out}_spend.csv"
wc -l "$out.csv" "${out}_spend.csv"

python3 -I "$p/hospital_orders.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/wardsolo" >"${out}_orders.csv"
python3 -I "$p/guard_care.py" --scores "$out.csv" "$work/march/selfplan" "$work/march/wardsolo" >"${out}_care.csv"
```
