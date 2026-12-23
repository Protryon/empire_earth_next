# Sending all 48

The [earlier town attack experiment](CLASSIC_TOWN_ATTACKS.md)
won 767 much sooner and gave up two wins on 783 and 790.
We tried preserving that opportunity while keeping the
ordinary rule for smaller parties. A full party can still
miss a much better opportunity a few minutes later.

## When to make an exception

In every test a launch that already qualifies can go as
usual. An extra launch still needs a two-epoch lead, no threat
at home and no active raid. The departing party, after keeping
the home reserve, must be strong enough against the remembered
army plus twice the strongest defense. There must be at least
one such defense.

* `breakin` permits the exception only on the first town
  attack against each player, starting in Bronze.
* `crowdcrew` permits it whenever all 48 can go from Bronze.
* `darkcrew` also requires reaching Dark. `darksent` adds
  [roster logging](CLASSIC_ATTACK_ROSTERS.md) to the same rule.

## Selected games through 210 minutes

We picked the eight games from the two long comparisons.
Each starts in Prehistoric. A time in the table is a victory,
in minutes and seconds, rounded down. A dash means the game
reached the limit. Both policies won five games.

| Seed | Seat | Ordinary | Full party | Change in victory time |
| --- | ---: | ---: | ---: | --- |
| 761 | 2 | — | — | One attack instead of none |
| 763 | 2 | — | — | Same finish |
| 767 | 2 | 199:44 | 159:09 | 40 min 34 s earlier |
| 773 | 2 | — | — | Same finish |
| 779 | 2 | 185:58 | 166:52 | 19 min 6 s earlier |
| 780 | 1 | 172:40 | 172:40 | Same finish |
| 783 | 2 | 199:28 | 199:28 | Same finish |
| 790 | 1 | 185:06 | 187:57 | 2 min 51 s later |

[Town results](results/classic_pressure_topforce.csv) and
[orders](results/classic_pressure_topforce_push.csv) cover the first
four games. [River results](results/classic_pressure_fullforce.csv)
and [orders](results/classic_pressure_fullforce_push.csv) cover the
others. Durations come from individual end times. Resources,
force counts and order counts stop at the common sample in
each pair. For example, on 761 P2 at minute 210 the enemy had
19 troops against 42 under the ordinary rule. P2 had 93
against 97. On 779, P2 had just 109 troops against 237 when
the faster victory ended the comparison.

On the last four seeds [allowing only the first attack](results/classic_pressure_onelimit.csv)
won three games. On 790 it [sent three parties](results/classic_pressure_onelimit_push.csv)
with just 92 troops between them. The enemy still had 49
workers and 25 troops at the ordinary victory time. The
alternative never got the win.

## A costly head start in Bronze

We also [tried both changes](results/classic_pressure_launchlimit.csv)
from minute 45 on 767, 773 and 792. [Both early launches](results/classic_pressure_launchlimit_push.csv)
on 792 went badly. The original P1 left in Bronze at 79:57
and won at 91:13. With `breakin` the win came 16 minutes later.
With `crowdcrew` the first group left at 77:02 and the second
at 87:14. The [paired table](results/classic_pressure_finishtown_push.csv)
stops there. Two more parties left at 108:34 and 124:45.
Extending [that game](results/classic_pressure_finishtown.csv) put
the win at 125:38, a delay of 34 minutes and 26 seconds.
The extended ticks matched through minute 120.

The other four changed games sent their first extra party in
Dark or later. We [replayed 792 and 767](results/classic_pressure_lateforce.csv)
with `darkcrew` and compared every tick. It matched ordinary
792 to victory and the full-party replay of 767 to minute
150, including [its three launches](results/classic_pressure_lateforce_push.csv).
This split was chosen after seeing the results. It needs a
fresh test before changing the default.

## Reproduction

Use the [final town attack setup](CLASSIC_TOWN_ATTACKS.md#reproduction)
with simulator `e362e762cc`, `run299`, `set_base 854ad8df6b`,
the verified minute-45 saves and both sets of long controls.
The linked tables use the same samples and spending switches.
The helper below uses the `games` array populated by
`window_pressure`.

```bash
full_town() {
    local dir=$1 label=$2 tag=$3 n
    for n in "${seeds[@]}"; do
        play_pressure "$work/$dir" "$tag" "$n" "$((1+n%2))" 12600
    done
    score_pair "$work/$dir" selfplan "$tag" "$label" --module army.lua
    python3 -I "$p/push_orders.py" --scores "$work/$label.csv" \
        "$work/$dir/selfplan" "$work/$dir/$tag" >"$work/${label}_push.csv"
}
seeds=(779 780 783 790)
full_town riverlate onelimit breakin
full_town riverlate fullforce crowdcrew
seeds=(761 763 767 773)
full_town townlate topforce crowdcrew

window_attacks() {
    results "$1"
    python3 -I "$p/push_orders.py" "${games[@]}" >"$work/${1}_push.csv"
}
games=()
for n in 767 773; do play_window opening "$n" 2 45 150 breakin crowdcrew; done
play_window opening 792 1 45 120 breakin crowdcrew
window_attacks launchlimit
games=()
play_window closing 792 1 45 150 crowdcrew
window_attacks finishtown
old=$work/opening/crowdcrew/792/ticks
cmp -n "$(wc -c <"$old")" "$old" "$work/closing/crowdcrew/792/ticks"
games=()
play_window latetrial 767 2 45 150 darkcrew
play_window latetrial 792 1 45 150 darkcrew
window_attacks lateforce
cmp "$work/latetrial/darkcrew/767/ticks" "$work/opening/crowdcrew/767/ticks"
cmp "$work/latetrial/darkcrew/792/ticks" "$work/saves/selfplan/792/resume-2700000/ticks"
lua "$p/town_attack_tests.lua" "$work/scripts"
```
