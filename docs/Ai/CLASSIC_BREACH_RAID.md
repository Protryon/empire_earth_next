# What should the guns do after a wall falls?

On map 2773 the siege group broke the wall at (58,49). As it
fought off cavalry it forgot the opening. Its next shot went into
the adjacent wall at (59,49). Across the next 260 seconds two of
the 29 raiders died and the group killed no workers.

Classic now [records the opening](../../data/ai/classic_lua/siege.lua)
as soon as the target disappears and the group can see that the
tile is clear. The escorts keep their combat targets. If the sortie
ends inside the usual nine-second assembly period, a gun can still
make its normal move to the near edge. The group checks the tile again
before ordering that move. A visible replacement gate or wall closes
the opening, even during construction. After a longer fight, the gun
stays with the group.

With that change alone the group fired next at a gate five tiles
along the same wall. One raider died and military exchange improved
by 1,400, but the raid still reached no workers.

## Give the raid a way through

At a shallow angle the gate can look like a second barrier when
projected onto the route to the goal. If a raid just destroyed a
completed segment, check the immediately adjacent tiles for a straight
row or column. When the goal is off that line, ignore other pieces
along it within twelve tiles of the opening.

* Keep the ordinary targeting rule at a corner, at an isolated gap,
  after hitting a foundation, or when the objective is along the wall.
* End that exception after three minutes even if the gap is still
  visible. A different task or destination cancels it immediately.
  A second wall beyond the gap and an armed tower can still be targets.
* Ordinary attacks and pushes keep their original target selection.
  The [first experiment](CLASSIC_BREACH_FOLLOW.md) applied the
  exception too broadly and delayed a win by more than 13 minutes.

On 2773 all 29 raiders now survived the observation period and
killed **12 workers**, six gathering iron and six gathering wood.
The group's military exchange rose from +2,680 to +3,000. The earlier
experiment and this version reached the same result there.

## Check the surrounding battles

The [short replays](results/classic_breach_raid_windows.csv) start
at eleven wall losses. Four have additional runs with one, five and
ten extra draws on the first relevant update. Keep the original
departure roster, including upgraded IDs. Count losses after the
breach. This excludes the wall itself. The 2772 attack noticed its
opening in 228 ms instead of 2,280 ms without changing its orders.
Only 2773 changed the group's kills or losses.

The [history checks](results/classic_breach_raid_histories.csv) match
4,938 ticks on each side to the corresponding uninterrupted games.
The [complete games](results/classic_breach_raid_duels.csv) cover
16 Low maps and one High map from Prehistoric, testing the change
on each seat separately. The two tests on one map share a control.
The two additional Bronze hiring checks are listed separately in
the data and excluded from the 34 comparisons below.

Only the attacking seat on 2773 changed an order. Both versions
finished with eight wins, eight losses and 18 time limits. Our side
lost one more citizen and the opponent lost 37 more on 2773 across
the entire game. The delivery lead improved by 1,085, the military
exchange by 1,895 and the worker exchange by 1,800. That gives
+4,780 net, a mean of +140.59 across all 34 tests and a median
of zero. This is evidence for the specific decision. It gives no
evidence of a higher overall win rate.

As in the first study, net includes the lead in resources delivered
and every unit lost at listed cost. It leaves out buildings, refunds
and lost future income. Compare at the last common sample.

The [extra draws](results/classic_breach_raid_repeats.csv) test
the same three maps as before. The number of added draws varies
within a map. These are sensitivity checks on the same battle.
All 18 full games reproduced their shorter branches over a combined
7,866 ticks. The revised rule kept the original orders in every
pair on 2770 and 2772. The win on 2772 came at its original time.

| Map | Ordinary net change | 1 draw | 5 draws | 10 draws | Mean | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 2770 | 0 | 0 | 0 | 0 | 0 | 0 |
| 2772 | 0 | 0 | 0 | 0 | 0 | 0 |
| 2773 | +4,780 | +4,372 | +4,372 | +4,372 | +4,474 | +4,372 |

## An older battle exposed a timer effect

In a [second sample](results/classic_breach_raid_extra.csv) we
selected seven breaches during raids where the guns had retargeted a nearby aligned
wall or gate. Six kept the same losses and kills. Two of those
observations follow the same group on 2770. Treat the sample as
a test of specific decisions. It cannot estimate the frequency of
this problem in new games.

On 1974 the next target changed from a second wall to a tower.
The gun died in both games and the tower survived. Classic normally
allows extra time for active siege fire at the end of a raid.
The second wall kept the old raid active 20.52 seconds longer.
We exchanged the release times to isolate the two decisions.
All four draw counts gave the same results for the original 24
raiders over 260 seconds.

| Next target | Release after departure | Raiders lost | Enemy workers killed | Military exchange |
| --- | ---: | ---: | ---: | ---: |
| Second wall, original | 441.18 s | 24 | 1 | −1,715 |
| Second wall, early release | 420.66 s | 5 | 1 | +100 |
| Tower, new rule | 420.66 s | 9 | 2 | −120 |
| Tower, late release | 441.18 s | 13 | 6 | −600 |

The tower target saved eleven soldiers at the late release and
cost four at the early release. Ending the raid sooner helped
survival under both tactics. Keeping it active against the tower
killed four more workers. The two forced timings are experiments
only. The default still uses the normal raid clock.

The [same soldiers](results/classic_breach_raid_service.csv) can
receive new assignments. Tower fire killed 18 in the original group
and five with the new rule by 260 seconds. All 15 survivors in the
revised group appeared in a later dispatch by then. At ten minutes
the new group had four to nine survivors and 23 to 29 credited kills
including two or three citizens. The old group had zero survivors
and 16 kills including one citizen. A worker kill requires a matching
hit on the same tick. Credit each kill once even when the soldier has
served in multiple groups.

All eight [complete games on 1974](results/classic_breach_raid_extra_games.csv)
matched the saved encounters for 2,816 ticks in total. All hit the
time limit. The net changes were −560, −2,742, +17,440 and +8,082,
giving a mean of +5,555 and a median of +3,761. The opponent lost
17 to 56 more citizens. Our final army ranged from 77 smaller to
51 larger. The short survival gain is much more consistent than
the final position.

## Reproduce the checks

Use the [first experiment's settings](CLASSIC_BREACH_FOLLOW.md#reproduce-the-comparisons)
and the same seed, civilization and overlay seat on both sides. The
new arm is `openRaider`. Substitute `safeOpenRaider` for the changed
farm seat and `safePlotsNoRaider` for a farm seat restored to its
original siege module. Use `bronzeSpareRaider` or
`bronzeSquadNoRaider` for the two extra hiring checks. On 2773, set
the bank and save directories as in the first experiment and use
the current siege script.

```bash
p=tools/classic_ai/pilots/recovery
mkdir -p "$arms/rngbaseGap00" "$arms/rngopenRaider00"
cp data/ai/classic_lua/siege.lua "$arms/rngopenRaider00/"
args=("$source" "$arms" "$branches" "$full" --at 8306455 --start 8380313
      --draw-at 8380826 --seat 1 --control-seat 2 --counts 0 1 5 10
      --policies baseGap openRaider --periods 90 260)
python3 -IB "$p/breach_follow.py" "${args[@]}" --prepare
# Run the prepared branches from the verified save, then score them.
python3 -IB "$p/breach_follow.py" "${args[@]}" --score raid-2773.csv
```

For 1974 start from the [older PGO build](CLASSIC_BARRACKS_RECOVERY.md)
with SHA-256 beginning `c43b19697b56` and scripts from `3559de1051`.
Keep the original tower withdrawal logic. Apply only the siege change
from this study. Seat one has the [farm tower pilot](../../tools/classic_ai/pilots/recovery/escort_trials/fieldPost.patch)
and the usual zero-draw Copper marker. Seat two attacks. Request
the save at 5,506,510 ms and score from 5,531,510 ms. The observed
window starts over 24 seconds after the save. This binary can omit
first-tick hits and deposits from a resumed game log. We checked
these events against both the resumed trace and the original run
and matched the later events. Use the uninterrupted runs to count
later assignments.

For the two timing checks change only `raid_goal` while the group
still has the same destination and a recorded opening. On the old
script `skipExtraWall` declines any extension in this case. With the
new script `holdRaider` returns the opening until 65 seconds after
recognition and declines further extensions. The actual raid checks
are discrete. Confirm the end times from `army.raid done` by
subtracting the duration to match each departure.

For the ordinary and perturbed games use the two full-game banks
from that run and its patched siege file in `$retrofit`.

```bash
printf 'seed,seat,offset\n1974,1,0\n' > seat.csv
run=(python3 -IB "$p/breach_duels.py" "$old1" "$old2" seat.csv)
opts=(--siege "$retrofit" --baseline fieldPost --modules build.lua --reverse)
"${run[@]}" plain.csv "${opts[@]}" --trial openRaider
"${run[@]}" draws.csv "${opts[@]}" --repeat baseGap openRaider \
    --draw-at 5532137 --counts 1 5 10
python3 -IB "$p/raid_service.py" "$old1" plain.csv draws.csv \
    --start 5531510 --periods 90 260 600 1200 3000 --output service.csv
```
