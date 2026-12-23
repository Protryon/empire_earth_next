# Where land raids go

On 713 P2, 24 soldiers left at 51:23. Their destination was
(70,66), an offshore fishing spot. The land party could not get
there. About 112 seconds later the 22 remaining soldiers turned
toward (53,22). Requiring a walkable destination sent them toward
that second site immediately. The group had already encountered
enemies on the way, so time aiming offshore is not all time idle.

## What Classic can see

A gathering spot records a sighting of a citizen or fishing boat.
The first sighting supplies the coordinates. Another sighting
within eight tiles can update its time without changing the
coordinates. Classic remembers up to eight spots per opponent.
When choosing among them, it can skip a known tower, the place
just reached and, for groups with `same_land`, a destination
outside walking reach. The fallback town goes through that same
reach check. The engine allows a land tile within three squares
of an endpoint. This tests connectivity. It gives no estimate
of travel time or safety along the route.

The small Stone spear raids and the mine warning response
already requested that check. The larger regular land raids
could aim at a boat. `walkraid` enables the check for land
raids from Copper, on every change of target. This leaves the
group library, naval attacks and crossing plans alone.

## What happened in 14 games

[Observed targets](results/classic_pressure_party_sights.csv) cover 1,268
checks of 56 distinct raid groups during the windows. Some groups
were out at the start. Others finished between samples. These
figures describe only the groups observed with a destination.

* Seven groups targeted unreachable water. Three were on 713,
  three on 714 and one on 720.
* Forty-six saw a citizen within 12 tiles of their center. Only
  23 had a visible citizen within eight tiles of their goal.
  The citizen near the soldiers could be some distance from
  the intended target.
* At first observation, 13 groups were heading to a sighting
  older than three minutes. Another nine goals had no recorded
  spot at those coordinates.
* Fifty-three groups escaped. For 25 of these the last sampled
  center was within ten tiles of a previous retreat in the last
  six minutes. A recurring fight can be worth taking. We tested
  the effect of a longer pause separately.

In [four initial replays](results/classic_pressure_landroute.csv)
the reachable target rule changed only 713. The changed seat
lost one fewer land citizen and 13 fewer soldiers. It had seven
more workers, 16 fewer soldiers and reached Bronze 46 seconds
earlier. We then included the two other maps with unreachable
targets and a map with repeated fighting.

## Counting the raid itself

Live Classic writes `party.sent` on launch from Copper onward,
in chunks of up to 20 members. `party.swap` identifies a unit
when the army next sees it under a new ID. These are trace
records only. They give later human playtests the roster needed
to separate attacks by raiders from other fights at the same time.

The [party report](../../tools/classic_ai/pilots/recovery/raid_parties.py)
uses the actual members after the call to add them to a group.
It starts at launch, ends at disband, group removal or the
common cutoff, and includes the escape. Soldiers can appear in
successive raids. A strike after release does not count for the
old group. Each death needs a hit in the same millisecond against
that victim from the opposing seat. Only the last source to hit
the victim counts. Matching the worker's ID keeps other deaths
nearby out of the count. Iron and gold refer to the job recorded
at first contact, before the worker runs or fights.

The older soldier loss lines had no victim ID. For them the
report accepts a single matching hit victim on the same tile at
that time and records the count in `by_tile`. New soldier lines
include `id` and `last`. Building losses also require the final
hit and a matching last attacker. The building columns separate
completed structures from foundations. A recorded departure
without the hit is insufficient.

The [four-map party records](results/classic_pressure_party_orders.csv)
keep the military exchange at listed training prices. These are
the kills attributable to the launched roster. Missing hits,
upgrades that change a member's ID and a cutoff partway through
a fight can all reduce the counts. A whole match includes other
groups, civilian losses and changes in production.

| Policy | Raids | Hit no target | Killed citizens | Iron or gold | Soldiers killed / lost | Military value killed / lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Ordinary (`raiderswatch`) | 36 | 5 | 53 | 6 | 102 / 88 | 6,440 / 5,450 |
| Reachable (`crossland`) | 35 | 4 | 59 | 7 | 84 / 77 | 5,460 / 4,850 |
| Three-minute pause (`regroup`) | 28 | 2 | 43 | 8 | 80 / 88 | 5,010 / 5,520 |
| Two-minute pause (`shortgap`) | 33 | 3 | 57 | 5 | 79 / 78 | 4,980 / 4,810 |
| Avoid last fight (`flankraid`) | 29 | 3 | 46 | 6 | 83 / 79 | 5,400 / 4,970 |
| Prefer metal (`oreparty`) | 29 | 4 | 52 | 6 | 67 / 74 | 4,080 / 4,580 |
| Both (`oreflank`) | 29 | 3 | 46 | 6 | 83 / 79 | 5,400 / 4,970 |

[Pauses](results/classic_pressure_parties.csv) changed the one-minute
delay when the previous escape from that enemy was within ten
tiles and six minutes. Those pilots kept ordinary targeting.
The three-minute pause cost 19 land citizens and 39 workers at
the cutoff. The two-minute pause saved 14 land citizens but
left 25 fewer soldiers, with three fewer enemy citizen deaths.

[Opening target tests](results/classic_pressure_party_aim.csv) added to
the reachable destination rule. The flank test skipped recent
spots close to, or on a line through, the last bad fight.
The metal test favored recent reachable sightings near known
iron or gold with resources left. It could reroute toward a
prospective mine even when the citizens were doing other jobs.
It added 13,953 in deliveries and 51 workers over the ordinary
control. Map 714 alone added 12,186 in deliveries. The raiders
killed six recorded miners against seven with reachability alone.
An economic gain in this sample does not establish better metal
denial.
## Six more maps

These [new windows](results/classic_pressure_bayaim.csv) use the faster
simulator and the Classic scripts at `1bf0016232`. We chose
maps with frequent raids. These are favorable seats for Classic,
with the enemy losing 383 land citizens against 89 on our side
even in the controls. They provide repeated observations of
raid behavior. They cannot tell us a typical win rate.

The recorder now follows [member ID changes](CLASSIC_ARMY_IDS.md)
when the army notices an upgrade. It still misses anything
between the upgrade and the next refresh. The [recorded raids](results/classic_pressure_bayaim_orders.csv)
and the whole window tell different parts of the story.

| Six selected seats | Ordinary (`baywatch`) | Reachable (`crosscrew`) | Prefer metal (`orecrew`) |
| --- | ---: | ---: | ---: |
| Raids tracking members | 61 | 64 | 59 |
| With a citizen kill | 39 | 46 | 47 |
| Citizen kills by these parties | 202 | 214 | 268 |
| Of which recorded miners | 6 | 8 | 7 |
| Soldiers killed / lost by parties | 204 / 148 | 211 / 162 | 179 / 145 |
| Party military exchange | +3,895 | +3,155 | +1,365 |
| All land citizen deaths, own / enemy | 89 / 383 | 71 / 411 | 77 / 428 |
| Military deaths | 577 | 529 | 521 |
| Workers left | 1,089 | 1,065 | 1,095 |
| Army left, own / enemy | 391 / 49 | 381 / 22 | 481 / 23 |
| Own deposits | 316,849 | 315,324 | 314,343 |
| Enemy gold / iron deposited | 16,278 / 21,931 | 16,228 / 19,952 | 16,287 / 21,018 |
| Overall military exchange | −4,505 | −3,750 | −3,290 |
| Net advantage | +143,772 | +151,098 | +147,775 |

The 16 gold-directed raids killed 84 citizens, including four
known miners. The four iron-directed raids killed four citizens,
none recorded as miners. Choosing a spot near a metal patch can
find a crowd. It is still a weak way to ensure that raiders
disrupt mining. Reachability alone reduced the opponent's iron
deliveries by more here.

All six reached Bronze in every version. On 730 the advance
slipped from 73:39 to 92:28 with either change. The first
destination changed at 49:36. In the new game, a retreat near
(64,73) at 74:33 cleared the gold assignments. At 75:25
Classic released the [epoch reserve](CLASSIC_RESERVES.md).
It had 669 of 1,320 gold. A Prophet and a Priest used 325.
Five Samsons at 65 each brought the stock down to 19 in
the same step. The sixth order was refused. By minute 80
the seat had over 4,000 food and 1,700 wood but only 144 gold.
The gap includes an earlier delay in requesting Bronze. This
is a reason to inspect the spending decision independently of
the choice of raid target.

## Checking the traces

On 730, 736, 737 and 739, we played the first 5,800 seconds
from Prehistoric with the new loss IDs and `baywatch` in one
seat. All four tick files matched the original prefixes. Every
one of 1,174 soldier loss lines carried both fields. The report
linked 116 enemy military deaths and 99 friendly military deaths
to these parties. Repeating the calculation after stripping
the two fields yielded 116 and 94 respectively. In those same
logs both calculations identified 169 citizen kills.

## Reproduction

Use the Bash [duel setup](CLASSIC_BUILDING_PRESSURE.md#reproduction)
and [window helpers](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
with the current report tools and pilot recipes. The games start
in Prehistoric with Low resources and random civilizations.
Set `exe` to the release simulator at `d5087a365e` first.

```bash
runner=$work/be
mkdir "$runner"
git archive be85afd5a3 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 35237ed6f4
for seed in {713..728}; do
    play_pressure "$work/saves" selfplan "$seed" "$((1+seed%2))" 9000 2700000
done

results() {
    python3 -I tools/classic_ai/territory_rows.py --deposits --withdrawals --fishing \
        "${games[@]}" >"$work/$1.csv"
}
games=()
for seed in 713 719 723 726; do
    play_window routes "$seed" "$((1+seed%2))" 45 80 partywatch walkraid
done
results landroute
for seed in 714 716 717 720 721 722 724 725 727 728; do
    play_window routes "$seed" "$((1+seed%2))" 45 100 partywatch
done
python3 -I "$p/raid_parties.py" --sites "${games[@]}" >"$work/party_sights.csv"

games=()
for seed in 713 714 720 727; do
    end=100
    if [[ $seed == 713 ]]; then end=80; fi
    play_window choices "$seed" "$((1+seed%2))" 45 "$end" raiderswatch crossland regroup shortgap
done
results parties
before=("${games[@]}")
games=()
extra=()
for seed in 713 714 720 727; do
    end=100
    if [[ $seed == 713 ]]; then end=80; fi
    games+=(--trial crossland "$work/choices/crossland/$seed")
    play_window choices "$seed" "$((1+seed%2))" 45 "$end" flankraid oreparty oreflank
    for tag in flankraid oreparty oreflank; do
        extra+=(--trial "$tag" "$work/choices/$tag/$seed")
    done
done
results party_aim
python3 -I "$p/raid_parties.py" "${before[@]}" "${extra[@]}" >"$work/party_orders.csv"
```

Use the release simulator at `d2a10c3159` for the next set.
Scripts for the two seats share the same installation. Each
pilot changes only the selected seat's army module.

```bash
runner=$work/save298
mkdir "$runner"
git archive 2b098bdf36 data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base 1bf0016232
for seed in {729..744}; do
    play_pressure "$work/saves" selfplan "$seed" "$((1+seed%2))" 9000 2700000
done
games=()
for seed in 730 736 737 739 741 744; do
    end=100
    if [[ $seed == 736 ]]; then end=95; fi
    play_window choices "$seed" "$((1+seed%2))" 45 "$end" baywatch crosscrew orecrew
done
results bayaim
python3 -I "$p/raid_parties.py" "${games[@]}" >"$work/bayaim_orders.csv"
games=()
for seed in 730 739; do
    play_window choices "$seed" "$((1+seed%2))" 45 100 dryraid
    cmp "$work/choices/"{dryraid,crosscrew}"/$seed/ticks"
done
```

For the ID check set `exe` to the release build at `0a12055557`.
Use the same runner and Classic scripts as the six-map check.
The script reads actual logs too. For example, pass `--log 2 game.log`
for the second player. Logs from before the roster trace cannot
identify the party from the attack command alone.

```bash
for seed in 730 736 737 739; do
    seat=$((1+seed%2))
    play_pressure "$work/ids" baywatch "$seed" "$seat" 5800
    file=$work/ids/baywatch/$seed
    cmp -n "$(wc -c <"$file/ticks")" "$file/ticks" "$work/saves/selfplan/$seed/ticks"
    sed -E 's/grp=-1:-1 id=[0-9]+ last=[0-9]+/grp=-1:-1/' "$file/game.log" >"$file/old.log"
    python3 -I "$p/raid_parties.py" --log "$seat" "$file/game.log" --log "$seat" "$file/old.log"
done
```

## Full games and the default

From Copper on, regular land raids now request reachable
targets. The [test](../../tools/classic_ai/raid_targets_tests.lua)
checks an offshore sighting, a guarded site, a reachable
alternative, the fallback town and the case where none can be
reached. It also checks the Stone opening, home defense and
roster logging through a soldier upgrade.

We played each map from Prehistoric twice with a 150-minute
limit. The changed player alternates by seed. The opponent
keeps the same scripts throughout each pair. The
[first 16](results/classic_pressure_walkland.csv) use the version
before roster logging. The [next 16](results/classic_pressure_crosslands.csv)
use the newer simulator and the same roster logging on both
sides. Both sets have seven pairs with a changed simulation
tick. Outcomes use the actual end of each game. Other totals
use each pair's last common sample.

| Across 16 pairs | 729–744 before | Reachable | 745–760 before | Reachable |
| --- | ---: | ---: | ---: | ---: |
| Wins / losses / time limits | 5 / 3 / 8 | 4 / 3 / 9 | 1 / 1 / 14 | 2 / 1 / 13 |
| Bronze / Dark / Middle or later | 14 / 11 / 9 | 14 / 11 / 9 | 15 / 12 / 9 | 15 / 12 / 9 |
| Own / enemy land citizen deaths | 1,332 / 1,753 | 1,297 / 1,836 | 1,684 / 1,535 | 1,582 / 1,585 |
| Boats lost | 192 | 197 | 279 | 271 |
| Military deaths | 2,400 | 2,316 | 2,861 | 2,847 |
| Buildings lost | 594 | 586 | 847 | 854 |
| Workers left | 1,925 | 1,921 | 1,861 | 1,888 |
| Army left, own / enemy | 826 / 731 | 780 / 776 | 715 / 966 | 955 / 995 |
| Deposits | 1,391,747 | 1,385,522 | 1,500,354 | 1,520,933 |
| Enemy deposits | 1,341,585 | 1,319,166 | 1,685,781 | 1,671,556 |
| Enemy iron / gold deposited | 160,803 / 153,530 | 156,519 / 151,555 | 207,574 / 191,786 | 208,389 / 189,161 |
| Military exchange at cost | +5,465 | −4,145 | +18,670 | +21,925 |
| Net advantage | +80,200 | +94,643 | −161,596 | −115,736 |

The [party records](results/classic_pressure_crosslands_raid_parties.csv)
in the second set show 110 tracked departures before and
101 after. In both cases 71 parties killed a citizen. The
members' confirmed citizen kills **fell from 466 to 381**.
On 750 alone the count went from 85 to two. The first change
was at 104:46, after the same 22 soldiers left. The group
fled after 139 seconds instead of 318. The new game had five
fewer raids and one fewer town attack.

[The first set's town orders](results/classic_pressure_walkland_push.csv)
show 12 attacks becoming ten. On 737 a win at 128:21 became
a time limit. [The second set's orders](results/classic_pressure_crosslands_push.csv)
show ten becoming 12. On 754 the first town attack moved
from 133:49 to 106:48. There were three attacks instead of
one and a win at 145:31 in place of the time limit. On 749
alone our land losses fell by 82 and enemy land deaths rose
by 83. These few games account for much of the change.

The case for the default is direct. A land party has no way
to follow a boat offshore. Both sets also ended with fewer
land losses and more enemy land deaths in total. The outcomes
give six wins and four losses either way, with 22 time limits.
There is no evidence here of a higher win rate or of more
reliable attacks on miners. Approaching a busy coast and
choosing when to attack the town still need separate checks.

## Replaying the full games

Use the second set of 16 saves above, `d2a10c3159`,
the `save298` runner, and `set_base 1bf0016232`.
Use [score_pair](CLASSIC_REPAIRS_AND_STORAGE.md#reproduction)
to score both sets at the common cutoff. `dryraid` changes only
the target check in this first set.

```bash
seeds=({729..744})
for seed in "${seeds[@]}"; do
    play_pressure "$work/saves" dryraid "$seed" "$((1+seed%2))" 9000
done
score_pair "$work/saves" selfplan dryraid walkland --module army.lua
```

For the new maps, set `exe` to the release build at `e362e762cc`.
Use its installation and the scripts with member logging on both
sides. The [member report](../../tools/classic_ai/pilots/recovery/raid_parties.py)
reads the full logs through the last common sample.

```bash
runner=$work/run299
mkdir "$runner"
git archive e362e762cc data/ai data/db data/lang tools | tar -xf - -C "$runner"
set_base c497ad81fa
seeds=({745..760})
for seed in "${seeds[@]}"; do
    seat=$((1+seed%2))
    play_pressure "$work/saves" selfplan "$seed" "$seat" 9000 2700000
    play_pressure "$work/saves" crosscrew "$seed" "$seat" 9000
done
score_pair "$work/saves" selfplan crosscrew crosslands --module army.lua
python3 -I "$p/raid_parties.py" --scores "$work/crosslands.csv" \
    "$work/saves/selfplan" "$work/saves/crosscrew" >"$work/crosslands_raid_parties.csv"
lua tools/classic_ai/raid_targets_tests.lua "$work/scripts/crosscrew/classic_lua/army.lua"
```

## How the 750 raids separated

A [replay from minute 45](results/classic_pressure_coasttargets.csv)
reproduced the first 6,394 saved-game ticks for the changed seat
through minute 136. [The destination records](results/classic_pressure_coasttargets_sights.csv)
put group 28 at (33,64) a few seconds after setting out. The
original target (79,28) was unreachable water. A boat was
visible there later. With the change the group chose (67,28)
on land. At 105:15 it could see seven workers near its goal.

Both groups ran into soldiers around (53,49). Each killed
one citizen. In the control the group killed 20 soldiers and
lost 16. With the reachable target it killed 11 and lost 13.
**All 83 fewer citizen kills were on subsequent departures.**
There was one more group with the new rule, against six more
in the control. Looking only at the total would suggest that
aiming at the boat was especially productive. The first fight
does not support that interpretation.

With the `run299` installation and the 750 save above, run
the [observers](../../tools/classic_ai/pilots/recovery/coastwatch.patch)
with and without the target rule. The following check compares
the second observer with the corresponding full game using the
same alignment as the save verification.

```bash
games=()
play_window coastroute 750 1 45 136 coastwatch crosssight
results coasttargets
python3 -I "$p/raid_parties.py" --sites "${games[@]}" >"$work/coasttargets_sights.csv"
python3 -I - "$work/saves/crosscrew/750" "$work/coastroute/crosssight/750" <<'PY'
import sys
from pathlib import Path
sys.path.insert(0, "tools")
import sim_oracle as sim
a, b = (sim.tick_lines(Path(p) / "ticks") for p in sys.argv[1:])
status, detail = sim.load_difference(a, b, int(b[-1][1]["ms"]))
assert status == "ok", detail
print(detail)
PY
```
