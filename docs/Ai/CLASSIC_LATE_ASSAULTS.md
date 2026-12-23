# Can a large army finish a fortified opponent?

The [four-hour rematch](CLASSIC_GAME3_REMATCH.md) left 23 mixed
games undecided. We picked six where current Classic ended with
at least 70 soldiers and more military strength than the playtest
opponent. The test begins at minute 190 and ends at 240. The
choices use the final position to find places to investigate.
The AI still uses only its normal observations when playing.

## What was stopping a town attack?

On 1161 current Classic finished with 244 soldiers and its opponent
with five. The military commander, raiders and town attack planner
can all have different orders. During the last 50 minutes the
[town planner](../../data/ai/classic_lua/army.lua) saw an enemy
workforce peak of 186, above its own worker count at every check.
That alone would keep it home. Ignoring this condition would
still leave it well short of the force it wanted.

We [recorded the checks](results/classic_pressure_peaklook.csv)
in all six games. Each observer replay matched the control ticks.
The planner needs at least 20 candidates before comparing strength.
Even then it has to leave a reserve, so it can still lack the 20
soldiers needed to leave. The strength comparison uses up to 96
candidates and normally sends at most 48. A party already out on
a raid can also delay departure. The samples below are repeated
looks at the same town, not independent chances to win.

| Seed, current seat | Checks | ≥20 candidates | Workforce below observed peak | Would pass strength on soldiers alone | Highest strength ratio including defenses |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1153 P1 | 292 | 291 | 0 | 280 | 128% |
| 1155 P2 | 293 | 83 | 0 | 83 | 25% |
| 1158 P1 | 293 | 292 | 293 | 292 | 197% |
| 1160 P1 | 292 | 228 | 0 | 221 | 76% |
| 1161 P1 | 292 | 240 | 292 | 240 | 88% |
| 1164 P1 | 270 | 187 | 0 | 159 | 48% |

None of 1,321 checks with enough candidates reached the required
200% against the remembered army and all armed buildings within
30 tiles of town. Removing the buildings from the calculation
would clear the strength check 1,275 times. Of those, 743 would
also meet the existing workforce condition. The attacker was
never behind in age at any of these observations.

## Comparing the departing party with one defense

We left the existing decision in place when it would already
attack. For an additional attack we required a known town,
at least the Middle Ages, no threat at home, at least 80
citizens, at least as many workers as the AI currently sees
and no age disadvantage. This applies to the regular
job-based land economy. The new comparison uses only the
chosen soldiers. Their strength must reach twice the sum of
the estimated opposing army and the strongest known armed
building in the town radius. Armed buildings retain their
usual quarter weight. One building can still be covered by
others. This is a test of whether to leave home. The party
keeps its normal targets, navigation and local retreat tests.

* `pushcolumn` needs 60 candidates to send 48. It can hold new
  raids while waiting for a party to return. It sent
  [five groups](results/classic_pressure_peakpeople.csv) from
  [three of the six seats](results/classic_pressure_peakchange.csv).
* `columnstay` allows those additional attacks to run for 30
  minutes instead of 15. `columnwide` keeps 15 minutes but
  accepts a target covered by one other defensive building.
  The normal limit is zero. We ran these only on the three
  seats that had sent a new attack.
* `columnlight` uses 30 minutes, the normal coverage rule and
  the ordinary minimum of 20 departing soldiers. It keeps
  at least four or one fifth of the candidates at home.
  `columnreserve` raises the reserve for the additional attacks
  to at least 20, enough for another minimum-size force.

### Did the damage last?

For the [first comparison](results/classic_pressure_peakbase.csv) the
attackers sent five new groups totaling 240 soldiers, but raids
fell from 54 to 47. The base-wide count of opposing completed
buildings lost with an attacker last hit fell from 403 to 388.
The opponent finished with 811 completed buildings either way.
Losses by the [individual assault parties](results/classic_pressure_peakpeople.csv)
capture only part of what happened on the map.

On 1161, the first 48 soldiers killed 28 citizens and destroyed
nine completed buildings and three foundations. After 15 minutes
39 were released alive. The next party killed 21 citizens and
destroyed nine buildings. Yet the other side had 61 workers
instead of 38 at the game limit. It started 40 buildings during
the 50 minutes, including 34 of a type already lost to the
attacker. The same class does not establish that a particular
building was replaced. Finished stock fell from 152 to 115 and
15 completed towers remained. In the unmodified game the stock
fell to 119 with 13 towers left.

| Three changed seats only | Current | More time | One covering defense |
| --- | ---: | ---: | ---: |
| Additional attacks | 0 | 5 | 6 |
| Raids | 28 | 13 | 22 |
| Opposing completed buildings lost to attacker | 256 | 278 | 283 |
| Opposing construction orders accepted | 101 | 132 | 112 |
| Opposing completed buildings left | 325 | 286 | 300 |
| Opposing towers left | 37 | 36 | 42 |
| Change in own military losses | — | +84 | −3 |
| Change in military exchange | — | −8,750 | −3,175 |
| Change in opposing workers left | — | +5 | +20 |

Allowing [more time or cover](results/classic_pressure_peakadjust.csv)
helped with [some buildings](results/classic_pressure_peakorders.csv).
The [attacking groups](results/classic_pressure_peakadjustgroups.csv)
killed 141 citizens with more time and 91 with wider coverage.
On 1161 more time held the opponent to 35 workers and 79
finished buildings at the last sample, but cost 64 extra
soldiers across the army. The two-worker difference in the
paired table uses the last shared sample. The four-hour result
above uses the game-end report, a few ticks later.

## What if smaller groups can leave?

| All six seats | Current | Full group | Ordinary minimum | Keep 20 |
| --- | ---: | ---: | ---: | ---: |
| New attacks | 0 | 5 | 8 | 7 |
| Soldiers sent | 0 | 240 | 313 | 272 |
| Raids | 54 | 47 | 36 | 41 |
| Opposing finished buildings lost to attacker | 403 | 388 | 377 | 389 |
| Of those, towers by class name | 11 | 7 | 17 | 10 |
| Opposing finished buildings left | 811 | 811 | 822 | 819 |
| Change in opposing workers left | — | +30 | −70 | +35 |
| Change in own citizen combat deaths | — | −2 | +84 | +16 |
| Change in military losses | — | +40 | +79 | +108 |
| Change in military exchange | — | −7,860 | −2,990 | −8,180 |
| Change in deposits | — | +6,605 | −520 | +1,395 |

The [ordinary minimum](results/classic_pressure_peaksmall.csv)
let [eight groups](results/classic_pressure_peaksmallgroups.csv)
kill 264 citizens and destroy 81 completed buildings. On
1161 it reduced the opponent to five workers at the last shared
sample. On 1160 the new party killed 28 workers without losing a
soldier. Our town lost 73 extra citizens across the window.
[Keeping 20 soldiers](results/classic_pressure_peakguarded.csv) avoided
the extra citizen losses on that map, but military
losses rose across the other games. The [seven new groups](results/classic_pressure_peakguardedgroups.csv)
themselves lost 55 soldiers.

[Construction with smaller parties](results/classic_pressure_peaklight.csv)
and [with a reserve](results/classic_pressure_peakreserve.csv) counts
accepted, distinct orders. The inferred additions column uses
finished stock at the end less finished stock at the start plus
all finished removals. It can include ownership changes. A party
already on its way out at the checkpoint on 1164 accounts for a
retreat without a new launch in the control. The finished stock
and tower counts use the shared interval, so they can differ from
the game-end summary.

**Keep the existing decision.** All six games were still open at
240 minutes under every rule tested on them. The ordinary
minimum merits a follow-up on protecting the home economy when
the town force departs. More attacks alone did little to close
these particular games.

## Reproduction

Use the [four-hour rematch setup and games](CLASSIC_GAME3_REMATCH.md#reproduction)
with current readers and overlays. The previous run used the
playtest scripts in the candidate seat. To branch the other seat,
stage the same pair with current Classic in the candidate seat and
save at minute 190. Check the two complete tick files before using
the verified resume. The frozen trial runner layers the experimental
army on top of `benchincome` with `--control`. Run from the repository
root in Bash. Output names omit `classic_pressure_`.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
export EE_AI_EXP=deposits,spending
exe=$bin/ee-sim-21cd0102dd
group_base 6f249e5364
for spec in '1161 1' '1158 1' '1155 2' '1160 1' '1164 1' '1153 1'; do
    read -r n seat <<<"$spec"
    play_pressure "$work/stretch" benchincome "$n" "$seat" 14400 11400000
    variants=(peakwatch pushcolumn columnlight columnreserve)
    case $n in 1153|1158|1161) variants+=(columnstay columnwide);; esac
    for tag in "${variants[@]}"; do
        dest=$work/finisher/$tag
        mkdir -p "$dest"
        python3 -I "$runner/tools/classic_ai/local_trial.py" "$dest/$n" --exe "$exe" \
            --source "$work/stretch/benchincome/$n" --candidate-seat "$seat" --incumbent "$base" \
            --control "$work/scripts/benchincome/classic_lua" --candidate "$work/scripts/$tag/classic_lua" \
            --at-ms 11400000 --until-seconds 14400
    done
done
d="$work"
python3 -I - "$d" <<'PY'
import json,sys
from pathlib import Path
root=Path(sys.argv[1])
for seed,seat,_,_ in [[1161,1,190,240],[1158,1,190,240],[1155,2,190,240],[1160,1,190,240],[1164,1,190,240],[1153,1,190,240]]:
    prev=root/"sunextra"/("benchgame3" if seat==2-seed%2 else "benchopp")/str(seed)
    again=root/"stretch/benchincome"/str(seed)
    a,b=[json.loads((p/"config.json").read_text())for p in (prev,again)]
    assert a["common"]==b["candidate"] and a["candidate"]==b["common"]
    assert a.get("candidate_seat",1)==3-seat and b.get("candidate_seat",1)==seat
    assert all(a[k]==b[k] for k in ("seeds","exe","seconds","switches","overlay","local_player_limits","opponent_civ","civ"))
    assert (prev/"ticks").read_bytes()==(again/"ticks").read_bytes(),seed
    assert (again/"resume-11400000/verified.json").is_file()
    print(seed,seat,"verified")
PY
d="$work/finisher"
folders=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in peakwatch;do folders+=("$d/$t/$n");done
done
python3 -I "$p/siege_opportunities.py" --observe "${folders[@]}" >"$work/peaklook.csv"
d="$work/finisher"
folders=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in pushcolumn;do folders+=("$d/$t/$n");done
done
python3 -I "$p/siege_opportunities.py" "${folders[@]}" >"$work/peakbase.csv"
out="$work/peakchange"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in pushcolumn;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/peakpeople"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in pushcolumn;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I "$p/raid_parties.py" --pushes --returns "${args[@]}" >"$out.csv"
d="$work/finisher"
folders=()
for n in 1161 1158 1153;do
    for t in columnstay columnwide;do folders+=("$d/$t/$n");done
done
python3 -I "$p/siege_opportunities.py" "${folders[@]}" >"$work/peakorders.csv"
out="$work/peakadjust"
args=()
for n in 1161 1158 1153;do
    for t in columnstay columnwide;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/peakadjustgroups"
args=()
for n in 1161 1158 1153;do
    for t in columnstay columnwide;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I "$p/raid_parties.py" --pushes --returns "${args[@]}" >"$out.csv"
d="$work/finisher"
folders=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnlight;do folders+=("$d/$t/$n");done
done
python3 -I "$p/siege_opportunities.py" "${folders[@]}" >"$work/peaklight.csv"
out="$work/peaksmall"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnlight;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/peaksmallgroups"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnlight;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I "$p/raid_parties.py" --pushes --returns "${args[@]}" >"$out.csv"
d="$work/finisher"
folders=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnreserve;do folders+=("$d/$t/$n");done
done
python3 -I "$p/siege_opportunities.py" "${folders[@]}" >"$work/peakreserve.csv"
out="$work/peakguarded"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnreserve;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing "${args[@]}" >"$out.csv"
out="$work/peakguardedgroups"
args=()
for n in 1161 1158 1155 1160 1164 1153;do
    for t in columnreserve;do
        f="$work/finisher/$t/$n";test -s "$f/positions.csv"
        args+=(--trial "$t" "$f")
    done
done
python3 -I "$p/raid_parties.py" --pushes --returns "${args[@]}" >"$out.csv"
```
