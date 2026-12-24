# Does a better first move save a retreating crew?

**Keep the current targeted withdrawal.** Sending the
whole group toward a different store saved 24 of the
146 workers in the first two minutes of four large raids.
After ten minutes the same group had lost 17 more people.
The first order can help. The next orders need attention.

## How often could the rule act?

In [development](CLASSIC_WITHDRAWAL_SIDES.md) moving the
whole crew to one site saved nine of the first 87 workers
after two minutes and eight after ten. The [follow-up](CLASSIC_ROLL_DEVELOPMENT.md#test-retreats-in-towns-where-workers-actually-encounter-a-large-raid)
keeps the usual worker selection, including partial
evacuations. If at least 20 workers are retreating from
five or more enemies toward the attackers, try a clear
store on their own side within 24 tiles of the hit. Keep
an existing shelter tower. Use this only in the home
area, after the original fallback check.

Start Classic against Classic in Prehistoric on 1705–1712,
Low Continental, random civilizations. Keep the opponent
on `7284b8dc55` and the measured player on [earlier mining](CLASSIC_MINING_LIVE.md)
in both versions. Use the same profile-guided build
with the balance query, 150 minutes per game and the
same seat for each map. The [first two draws](results/classic_roll_shelter_initial_games.csv)
changed no orders. Across [all four draws](results/classic_roll_shelter_all_games.csv)
there were still no changed orders. All 32 pairs matched,
including every tick. Both policies lost 727 workers in
combat, with five victories and 27 timeouts.

[Replaying the 12 games](results/classic_roll_shelter_probes.csv)
with at least one qualifying large order matched
126,528 ticks and 865,101 events after excluding only
the new diagnostic. Of [66 large groups](results/classic_roll_shelter_options.csv),
50 already had a direction that passed the test, eight
had a shelter tower and eight had no other suitable
store. The last eight all had a clear tower as a possible
alternative. Five had a Granary. Seven of those orders
were from one game on 1712. These are repeated decisions,
not eight independent raids. Five smaller groups had a
suitable store but fewer than 20 workers selected.

## What if we start with a known raid?

Screen the first six maps from the mining check, without
using deaths or results. In [48 controls](results/classic_roll_shelter_eligibility.csv)
there were 223 large orders in 17 games. Keep all four
draws in the six seats with any such orders. Across
[12 P1 pairs](results/classic_roll_shelter_p1_games.csv)
and [12 P2 pairs](results/classic_roll_shelter_p2_games.csv)
only four changed. The result stayed the same in each.
At the usual common sample, citizen deaths fell just
four in aggregate and lead after losses rose by 163 in
total. Keep these selected games separate from fresh maps.

One important difference disappears at the common
sample. On [1681 P1 with five extra draws](results/classic_roll_shelter_p1_groups.csv)
another game ended early. Only 39.387 seconds of the
first changed retreat were left, giving nine deaths
versus ten. The two games in that pair both ran to 150
minutes. For the following check only, use the earlier
end time **within each matched pair**. Keep the original
sample for economy, troops and the published scores.

## Follow the same people after the order

The first different move in each game has the same
workers, a different destination and matching events up
to that time. All four pairs allow ten minutes of
follow-up. Count a worker once per game, however many
orders they receive.

| First changed crew | Workers | Killed by two minutes | Killed by ten minutes | Delivered in ten minutes |
| --- | ---: | ---: | ---: | ---: |
| [1681 P1 +0](results/classic_roll_shelter_p1_follow.csv) | 30 | 8 → 1 | 8 → 12 | 825 → 899 |
| 1681 P1 +5 | 63 | 21 → 13 | 25 → 36 | 1,153 → 673 |
| [1683 P2 +1](results/classic_roll_shelter_p2_follow.csv) | 32 | 13 → 4 | 21 → 22 | 278 → 510 |
| 1684 P2 +5 | 21 | 2 → 2 | 2 → 3 | 1,041 → 1,057 |
| All four | 146 | 44 → 20 | 56 → 73 | 3,297 → 3,139 |

During the first two minutes 30 individuals who would
have died survived instead, and six died only on the
new route. Of those 30, 17 died in the next eight
minutes. Across all 146 people, the first ten minutes
provided 1,012 versus 1,016 worker-minutes before death
or cutoff. The number making at least one delivery
rose from 91 to 98. Across the whole town, deaths
fell from 59 to 28 within two minutes then reached
167 versus 105 within ten.

The [individual records](results/classic_roll_shelter_workers.csv)
show that 68 workers received a withdrawal toward a
different tile in the first ten seconds versus zero
under ordinary play. Among those killed in minutes
two through ten, seven of 12 had a militia withdrawal
as their last recorded order under ordinary play.
On the new route this rose to 44 of 53. All 53 had a
change of goal. That alone cannot establish the cause.
An enemy can follow them. Previous [restrictions on turning](CLASSIC_RETREAT_TURNS.md)
also made some retreats worse. Check whether the
next goal is still safe before keeping an old order.

## Reproduction

Use the [mining setup](CLASSIC_MINING_REPLAY.md#reproduction)
through `game` in a new directory. Before compiling, apply
[the balance query](../../tools/classic_ai/pilots/recovery/stock-query.patch)
in `src`. Set `exe` to the [profile-guided build](CLASSIC_GUIDED_BUILDS.md#build-notes)
of that modified `7284b8dc55`. Both players use this executable.
Use
an empty directory. The procedure below includes the
48 old controls for a clean rerun. In the campaign we
reused them after checking their configuration and
scripts.

```bash
make_arm() {
    local name=$1
    shift
    local off path patch file
    for off in 00 01 05 10; do
        path="$work/arms/rng$name$off"
        mkdir -p "$path/classic_lua"
        cp "$work/arms/rnghome$off/main.lua" "$path/classic_lua/"
        for patch in "$@"; do
            while read -r file; do
                if [[ ! -f $path/$file ]]; then
                    mkdir -p "$path/$(dirname "$file")"
                    cp "$work/classic/${file#classic_lua/}" "$path/$file"
                fi
            done < <(awk '/^--- a\/classic_lua\// {print substr($2,3)}' "$p/$patch.patch")
            (cd "$path" && git apply --no-index --whitespace=error "$p/$patch.patch")
        done
        for file in "$path/classic_lua/"*; do mv "$file" "$path/"; done
        rmdir "$path/classic_lua"
    done
}
make_arm checkmine roll-mining roll-paymine roll-checkmine
make_arm clearway roll-mining roll-paymine roll-checkmine roll-clearway
make_arm roadwatch roll-mining roll-paymine roll-checkmine roll-roadwatch

for n in {1705..1712}; do
    for off in 00 01 05 10; do
        for tag in checkmine clearway; do
            game "$work/clearway" "rng$tag$off" "$n" "$((1+n%4/2))" 9000
        done
    done
done
game "$work/clearway" rngroadwatch01 1711 2 9000
game "$work/clearway" rngroadwatch00 1712 1 9000
game "$work/clearway" rngroadwatch05 1708 1 9000
game "$work/clearway" rngroadwatch01 1706 2 9000
game "$work/clearway" rngroadwatch00 1706 2 9000
game "$work/clearway" rngroadwatch10 1706 2 9000
game "$work/clearway" rngroadwatch00 1708 1 9000
game "$work/clearway" rngroadwatch10 1708 1 9000
game "$work/clearway" rngroadwatch00 1711 2 9000
game "$work/clearway" rngroadwatch05 1711 2 9000
game "$work/clearway" rngroadwatch10 1711 2 9000
game "$work/clearway" rngroadwatch01 1712 1 9000

for n in {1681..1686}; do
    for off in 00 01 05 10; do
        for s in 1 2; do
            game "$work/liveore$s" "rngcheckmine$off" "$n" "$s" 9000
        done
    done
done
# Use the matched controls again.
for s in 1 2; do
    ns=(1681 1682 1686)
    if [[ $s = 2 ]]; then ns=(1683 1684 1686); fi
    for off in 00 01 05 10; do
        dst="$work/clearway$s/rngcheckmine$off"
        mkdir -p "$dst"
        for n in "${ns[@]}"; do
            test ! -e "$dst/$n"
            cp -al "$work/liveore$s/rngcheckmine$off/$n" "$dst/$n"
        done
    done
done
# End of control setup.
for s in 1 2; do
    ns=(1681 1682 1686)
    if [[ $s = 2 ]]; then ns=(1683 1684 1686); fi
    for off in 00 01 05 10; do
        for n in "${ns[@]}"; do
            game "$work/clearway$s" "rngclearway$off" "$n" "$s" 9000
        done
    done
done

bank="$work/clearway"
out="$work/clearExposed"
mkdir "$out"
python3 -I "$p/copper_exit_options.py" select "$bank" "$out/eligible_fresh.csv" {1705..1712}
python3 -I "$p/copper_exit_options.py" probe "$bank" "$out/eligible_fresh.csv" "$out"
python3 -I "$p/copper_exit_options.py" select "$work/liveore" "$out/eligibility.csv" {1681..1686} --mirrored

bank="$work/clearway";out="$work/clearQuick"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1705..1712} --offsets 0 5 --arm checkmine:research --arm clearway:research,militia --versus checkmine
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out" --base checkmine
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base checkmine --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" checkmine clearway --plan > "$out/plan"
test ! -s "$out/plan"

bank="$work/clearway";out="$work/clearFull"
python3 -I "$p/copper_panel.py" score "$bank" "$out" {1705..1712} --offsets 0 1 5 10 --arm checkmine:research --arm clearway:research,militia --versus checkmine
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out" --base checkmine
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base checkmine --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" checkmine clearway --plan > "$out/plan"
test ! -s "$out/plan"

bank="$work/clearway1";out="$work/clearExtra1"
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1681 1682 1686 --offsets 0 1 5 10 --arm checkmine:research --arm clearway:research,militia --versus checkmine
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out" --base checkmine --pair-end
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base checkmine --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" checkmine clearway --plan > "$out/plan"
test ! -s "$out/plan"

bank="$work/clearway2";out="$work/clearExtra2"
python3 -I "$p/copper_panel.py" score "$bank" "$out" 1683 1684 1686 --offsets 0 1 5 10 --arm checkmine:research --arm clearway:research,militia --versus checkmine
python3 -I "$p/copper_exit_cohorts.py" "$bank" "$out" --base checkmine --pair-end
python3 -I "$p/copper_casualties.py" "$out/losses.csv" "$out/games.csv" --orders --base checkmine --roots "$bank"
python3 -I "$p/copper_outcomes.py" "${bank}_long" --pair "$bank" "$out/games.csv" checkmine clearway --plan > "$out/plan"
test ! -s "$out/plan"

python3 -I - "$p" "$work" <<'PY'
import csv, sys
from collections import Counter
from pathlib import Path
sys.path.insert(0, sys.argv[1])
import copper_exit_cohorts as exits
work = Path(sys.argv[2])
data = []
for seat in (1, 2):
    games = list(csv.DictReader((work/f"clearExtra{seat}/follow.csv").open()))
    for g in games:
        t = int(g["ms"])
        end = t + 600000
        assert int(g["pair_end_ms"]) >= end
        path = exits.panel.folder_for(work/f"clearway{seat}", g)
        lines = list(exits.log.path_lines(path/"game.log"))
        order, = [o for o in exits.checked(lines, seat) if o["ms"] == t]
        roster = set(order["workers"])
        report = exits.orders.order_summary(lines, seat, per_death=True, history_for=roster)
        deaths = {c["worker"]: c for c in report.get("casualties", ()) if t <= c["ms"] < end}
        assert len(deaths) == int(g["all_dead_10"])
        assert len(roster.intersection(deaths)) == int(g["sent_dead_10"])
        paid = Counter()
        loads = Counter()
        for line in lines:
            if " deposit " not in line:
                continue
            event = exits.orders.EVENT.match(line)
            if event and int(event[2]) == seat and event[4] == "deposit" and t <= int(event[1]) < end:
                part = exits.log.kv(line)
                uid = int(part["unit"])
                if uid in roster:
                    paid[uid] += int(part["amount"])
                    loads[uid] += 1
        assert sum(paid.values()) == int(g["sent_paid_10"])
        for uid in sorted(roster):
            d = deaths.get(uid, {})
            orders = [r for r in report["histories"][uid]["orders"] if t <= r["ms"] < d.get("ms", end)]
            exits_again = [r for r in orders if r.get("withdrawal")]
            assert exits_again and exits_again[0]["ms"] == t
            first = exits_again[0]
            different = [r for r in exits_again if (r["a"], r["b"]) != (first["a"], first["b"])]
            last = d.get("before_death") or {}
            stand = d.get("ms", end) - t
            data.append(dict(seed=g["seed"],seat=seat,offset=g["offset"],worker=uid,policy=g["policy"],
                             until_death_or_end_ms=stand,dead=int(bool(d)),early=int(stand < 120000),
                             paid=paid[uid],loads=loads[uid],withdrawals=len(exits_again),
                             changed_goal=len(different),first_change=different[0]["ms"]-t if different else None,
                             last=last.get("withdrawal") or last.get("action"),killer=d.get("killer"),doing=d.get("now")))
a, b = [{(r["seed"], r["seat"], r["offset"], r["worker"]): r for r in data if r["policy"] == arm}
        for arm in ("checkmine", "clearway")]
assert a.keys() == b.keys() and len(data) == 292
print(Counter((a[k]["early"], b[k]["early"], a[k]["dead"], b[k]["dead"]) for k in a))
for side in (a, b):
    print(sum(r["until_death_or_end_ms"] for r in side.values())/60000,
          sum(bool(r["paid"]) for r in side.values()), sum(bool(r["changed_goal"]) for r in side.values()),
          Counter(r["last"] for r in side.values() if r["dead"] and not r["early"]))
exits.panel.write(work/"clearExposed/workers.csv", data)
PY
cmp "$work/clearQuick/games.csv" docs/Ai/results/classic_roll_shelter_initial_games.csv
cmp "$work/clearFull/games.csv" docs/Ai/results/classic_roll_shelter_all_games.csv
cmp "$work/clearExtra1/games.csv" docs/Ai/results/classic_roll_shelter_p1_games.csv
cmp "$work/clearExtra1/groups.csv" docs/Ai/results/classic_roll_shelter_p1_groups.csv
cmp "$work/clearExtra1/follow.csv" docs/Ai/results/classic_roll_shelter_p1_follow.csv
cmp "$work/clearExtra1/losses.csv" docs/Ai/results/classic_roll_shelter_p1_losses.csv
cmp "$work/clearExtra2/games.csv" docs/Ai/results/classic_roll_shelter_p2_games.csv
cmp "$work/clearExtra2/groups.csv" docs/Ai/results/classic_roll_shelter_p2_groups.csv
cmp "$work/clearExtra2/follow.csv" docs/Ai/results/classic_roll_shelter_p2_follow.csv
cmp "$work/clearExtra2/losses.csv" docs/Ai/results/classic_roll_shelter_p2_losses.csv
cmp "$work/clearExposed/eligible_fresh.csv" docs/Ai/results/classic_roll_shelter_eligible_fresh.csv
cmp "$work/clearExposed/eligibility.csv" docs/Ai/results/classic_roll_shelter_eligibility.csv
cmp "$work/clearExposed/probes.csv" docs/Ai/results/classic_roll_shelter_probes.csv
cmp "$work/clearExposed/options.csv" docs/Ai/results/classic_roll_shelter_options.csv
cmp "$work/clearExposed/workers.csv" docs/Ai/results/classic_roll_shelter_workers.csv
```
