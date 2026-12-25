# How far should infantry look for a gun?

A soldier separated from the guns can still be saved. In the first
nine contacts where the order changed, **five of the soldiers died in
the next minute under the old orders and two died with the withdrawal**.
The supporting gun never hit the tower that prompted the new move in
that minute. Those are different problems. A recall can work even when
we have failed to get a weapon into position.

The [close escort orders](CLASSIC_ESCORT_COVER.md) let a soldier fall
back behind a gun in the same group. This experiment also looks for a
weapon within 30 tiles of the tower, including other groups. It must
outrange the tower and be able to damage it. A soldier hit by a visible
tower heads for a reachable point four tiles outside its range, on the
soldier's side, clear of other known defenses. Keep the soldier out of
the ordinary charge for 14 seconds. The gun retains its own orders.

## What happened in the first minute?

The [orders](results/classic_reach_original_orders.csv) identify
individual moves. Follow just the first relevant soldier in each
affected game and that same ID in the control. Compare the same 60
seconds. Damage to the soldier includes every source. The tower column
includes its hits on **all** of our units. The last column counts damage
from the named gun to that particular building.

| Comparison | Contacts | Damage to soldier | Soldier deaths | Damage from tower | Gun deaths | Gun on tower |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [First withdrawal](results/classic_reach_original_paired.csv) | 9 | 904 → 99 | 5 → 2 | 4,501 → 3,805 | 2 → 1 | 450 → 0 |
| [Keep clear for one minute](results/classic_reach_minute_paired.csv) | 4 | 317 → 86 | 1 → 0 | 2,403 → 2,211 | 0 → 0 | 450 → 0 |
| [Withdraw before the hit](results/classic_reach_early_paired.csv) | 4 | 528 → 141 | 2 → 1 | 2,389 → 794 | 0 → 0 | 0 → 957 |
| [Recognize a possible tower](results/classic_reach_memory_paired.csv) | 4 | 319 → 288 | 2 → 1 | 2,187 → 1,428 | 0 → 0 | 319 → 957 |
| [Also check damage](results/classic_reach_hit_paired.csv) | 4 | 319 → 288 | 2 → 1 | 2,187 → 1,382 | 0 → 0 | 319 → 957 |
| [Add distant support to close cover](results/classic_reach_combined_paired.csv) | 10 | 1,436 → 133 | 7 → 2 | 6,391 → 5,397 | 1 → 0 | 1,575 → 1,575 |
| [Ask the battery to help](results/classic_reach_reply_paired.csv) | 9 | 99 → 99 | 2 → 2 | 3,805 → 3,472 | 1 → 1 | 0 → 0 |
| [Do not restart the move within four seconds](results/classic_reach_single_paired.csv) | 5 | 767 → 891 | 3 → 4 | 2,319 → 2,781 | 0 → 0 | 0 → 638 |

The support request expires after 30 seconds. It cannot override
another immediate threat or make the battery fire at a hidden object.
Four of nine games changed. See the first withdrawal shared by both
sides in every game, including the five cases that never changed.
Even when the signal arrived the gun's first job could still be
another tower.

For the repeat order test, the move log names the first unit in the
command and the trigger names a soldier hit. They do not always agree.
On 1844, seat one, ten draws, 16779715 was already moving and the first
ordered soldier was 16780143. Both took hits. Keep all six games in
the economic comparison and only the five with an unambiguous first
move in the contact comparison.

## Did the whole match improve?

These are short lists selected for particular contacts, including
overlapping games. Read each line against its own control. The
first fraction counts games with different orders over games tested.
The next two columns after the fraction count completed enemy guard towers destroyed and our
siege weapons lost. The remaining columns show the change in totals at
the last sample both games reached, up to 150 minutes. Citizen losses
are deaths in land combat. Exchange values enemy military losses less
ours at replacement prices. Lead compares resource deliveries after
the cost of losses, including workers and support.

| Orders | Changed | Towers | Guns lost | Our citizens lost | Their citizens lost | Army | Exchange | Lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| [Distant gun](results/classic_reach_original.csv) | 9/16 | 42 → 49 | 14 → 27 | −9 | +269 | +74 | +16,515 | +56,121 |
| [One minute](results/classic_reach_minute.csv) | 4/4 | 12 → 15 | 5 → 7 | −8 | +69 | −26 | +5,340 | +10,453 |
| [Before first hit](results/classic_reach_early.csv) | 4/6 | 12 → 14 | 6 → 9 | −22 | −17 | +55 | +9,895 | +13,047 |
| [Remembered tower](results/classic_reach_memory.csv) | 4/6 | 12 → 20 | 6 → 6 | −15 | +231 | +43 | +3,665 | +48,188 |
| [Minimum damage](results/classic_reach_hit.csv) | 4/6 | 12 → 19 | 6 → 7 | −17 | +235 | +52 | −90 | +33,969 |
| [Both withdrawals](results/classic_reach_combined.csv) | 10/16 | 65 → 58 | 14 → 22 | −14 | −173 | −129 | −2,600 | −5,676 |
| [Call for support](results/classic_reach_reply.csv) | 4/9 | 32 → 34 | 23 → 26 | −2 | +66 | −66 | −3,345 | −9,416 |
| [Fewer repeat moves](results/classic_reach_repeat.csv) | 5/6 | 38 → 41 | 18 → 20 | +1 | +159 | −115 | −2,700 | +12,138 |
| [Buy Catapult range](results/classic_reach_upgrade.csv) | 18/19 | 84 → 69 | 41 → 47 | −67 | −10 | +37 | +3,990 | −49,013 |
| [Stay near enemy citizens](results/classic_reach_returns.csv) | 7/16 | 39 → 33 | 10 → 10 | −4 | −144 | +42 | −6,055 | −23,023 |

* **One loss can hide the common result.** The first withdrawal
  improved lead in eight games and hurt it in one. Seven were
  identical. The average was +3,508 and the median was +258. The
  average remained at least +1,935 after removing any one map.
  Inspect the [gun losses](results/classic_reach_original_guns.csv)
  before blaming the withdrawal. On 1844 the first Catapult lasted
  650 seconds longer and dealt 27,980 damage instead of 9,429. A
  subsequent attack by a different group lost twelve Trebuchets.
* **Test both orders together.** With the new close withdrawal already
  enabled, distant support improved lead seven times, lost three and
  tied six. The average was −355, the median zero. One win, 1842 seat
  two with one extra draw, reached a −34,781 difference at the shared
  sample. The army [still won](results/classic_reach_combined_finishes.csv)
  at 11,707 seconds instead of 8,491. Removing that map gives +1,940
  per remaining pair. Retain the delay and the combat losses in the
  assessment.
* **One win can also flatter the average.** Without a visible source
  ID, use the attacker's player and a remembered guard tower close
  enough to explain the hit. Only withdraw the soldier. No one can
  attack the remembered ID on the strength of this estimate. The
  [first version](results/classic_reach_memory_orders.csv) guessed the
  exact tower on 28 of 43 moves. Eight came from another tower.
  Requiring at least half the class attack in damage made
  [26 of 30](results/classic_reach_hit_orders.csv) exact, three from
  another tower and one from a Crossbow. Repeated hits on one unit
  count as repeated decisions. The economic gain with that filter
  averaged +5,662, median −29. The gain on 1842 was +39,970. Without
  that map the average was −1,200. This leaves a promising tactical
  test and a weak estimate of its value to the economy.

## Other close calls

The [Catapult range purchase](results/classic_reach_upgrade_costs.csv)
improved the range shown on a subsequent target assignment for 15 of
18 purchasing games. The initial level cost either 80 wood and 80 gold
or 100 of each. On those particular guns' orders after purchase, damage
received from their assigned towers dropped from 556 to zero, while
damage dealt to those targets fell from 29,679 to 24,012. Across all
19 games [tower kills of guns](results/classic_reach_upgrade_guns.csv)
fell from eight to four. Total gun losses rose by six and the average
delivery result stayed negative after removing any single map.
[Two longer replays](results/classic_reach_upgrade_finishes.csv) resolve
different times to the same victories. This is a purchase at the start
of an escorted attack. The separate upgrade to the range of a defensive
tower stays in place.

The [return order](CLASSIC_RAID_RELEASE.md) test tells an exposed
raid to head home when it runs out of destinations, except with a
visible enemy citizen nearby. Across seven [affected parties](results/classic_reach_returns_crew.csv)
deaths within three minutes fell from 43 to seven and deaths to towers
from 37 to two. The attack cost the enemy 144 fewer citizens over
the games. Rescuing the force and getting it back to work are still
separate decisions.

## What holds across all the rolls?

We added two rules separately to the same close withdrawal baseline.
Each comparison starts from Prehistoric on maps 1841–1856, in both
seats with 0, 1, 5 or 10 extra draws at Copper. The original screens
overlap these 128 pairs. Equal weight per map gives 16 independent
map averages at most. One variant can also end the game earlier, so
its control's last common sample can differ from the other comparison.

| First different order | Contacts | Damage to the soldier | Deaths | Other victims of that tower | Damage to those others | Damage from the chosen gun to that tower |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Visible tower, distant gun](results/classic_reach_distant_full_paired.csv) | 41 | 5,283 → 2,799 | 31 → 16 | 139 → 174 | 20,403 → 20,346 | 5,029 → 5,136 |
| [Heavy hit, inferred tower](results/classic_reach_estimate_full_paired.csv) | 36 | 4,855 → 2,066 | 23 → 13 | 99 → 117 | 11,928 → 13,729 | 2,937 → 2,328 |

Follow each first contact for a minute or until the common limit.
One distant case ends after 14.9 seconds. Excluding it leaves the same
15 lives saved. In the [inferred orders](results/classic_reach_estimate_full_orders.csv),
83 of 125 decisions matched a single actual shooter, including 24 of
the 36 first contacts. Measure total damage to the named soldier
even when the tower attribution was wrong. The change of target matters.
With the estimate, other victims took 1,801 more damage from that
tower. The named soldier alone overstates the benefit.

| Matched games | Towers taken | Guns lost | Our citizens lost | Enemy citizens lost | Military exchange | Net delivery lead |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Visible](results/classic_reach_distant_full.csv) | 253 → 236 | 107 → 128 | 8,462 → 8,387 | 9,437 → 9,178 | +58,920 → +35,810 | +189,520 → +148,320 |
| [Inferred](results/classic_reach_estimate_full.csv) | 251 → 240 | 107 → 119 | 8,462 → 8,476 | 9,393 → 9,417 | +57,065 → +30,475 | +173,173 → +137,515 |

The median change per pair in both economic measures was zero.
Mean delivery lead fell by 322 and 279 per game. Drop any single
map and it still falls by 86–506 for [visible](results/classic_reach_distant_full_effects.csv)
or 91–586 for [inferred](results/classic_reach_estimate_full_effects.csv).
The exchange also worsens after dropping any one map. No winner
changed after [five visible](results/classic_reach_distant_full_finishes.csv)
and [three inferred](results/classic_reach_estimate_full_finishes.csv)
extensions. Both players still reached the cap in 94 and 95 pairs.

Keep close cover in normal games. Saving an exposed soldier is
repeatable. The gun may belong to another attack, and the rest of the
army remains exposed. Try bringing the escorts and guns together
before dispatch, then check whether they stay together under fire.
The [first dispatch checks](CLASSIC_BATTERY_ESCORTS.md) show how a
large request can turn into a column of guns with no escorts.

## Reproduce the comparisons

Use the development setup in [close cover](CLASSIC_ESCORT_COVER.md).
Copy the indicated reference arm and patch its files under
`tools/classic_ai/pilots/recovery/escort_trials`. Start extra
`army.lua` files from the original development AI. All names below
are also the patch stems unless specified.

* Apply `wideStep` to the original siege file on `livegun`. For the
  minute, early, memory and reply screens build `wideMinute`,
  `rimStep`, `blindStep` or `relayShot` on top of `wideStep`.
  Pair `blindStep` with the `guessShooter` army overlay. Add
  `heavyShot` and `weighShot` to those two files for the hit filter.
  The reply screen alone uses `wideStep` as the reference.
* On the `standoff` siege file use `wideCover` or `heavyCover`.
  The latter also uses the `guessShooter` then `weighShot` army
  file. The range trial applies `sightGuard` to the same starting
  siege file. For repeat orders, `keepLeg` changes the `safeplant`
  siege file. For the return trial, `tradeLeg` follows `narrowLeg`
  on the original `lib/groups.lua` with `livegun` as reference.
* Use `copper_withdraw.py --paired --shared --fire` for the reply
  and single move tables. Omit 1844 only in the latter table. Use
  `--preempt` for early moves. Use `copper_range.py --payments` to
  verify range purchases and `copper_raid_return.py` for raid crews.

Run from the project root. Point `root` at the parent of the two
development and two extended banks. Set `out` to an empty directory.

```bash
set -eo pipefail
p=tools/classic_ai/pilots/recovery
for kind in distant estimate; do
    arm=wideCover
    files=(siege.lua)
    if [[ $kind == estimate ]]; then arm=heavyCover; files+=(army.lua); fi
    base="classic_reach_${kind}_full"
    f="$out/$base"
    awk -F, 'BEGIN{print "seed,seat,offset"} NR%2==0 {print $1","$2","$4}' \
        "docs/Ai/results/$base.csv" > "$f-input.csv"
    python3 -IB "$p"/copper_counterfire.py "$root"/rng_buy{1,2} "$f-input.csv" "$f.csv" \
        --baseline standoff --trial "$arm" --modules "${files[@]}" --replace-siege \
        --effects "${f}_effects.csv" --longer "$root"/rng_time{1,2}
    cmd=(python3 -IB "$p"/copper_withdraw.py "$root"/rng_buy{1,2} "$f.csv")
    "${cmd[@]}" "${f}_orders.csv" "--$kind"
    "${cmd[@]}" "${f}_paired.csv" "--$kind" --paired --fire
    "${cmd[@]}" "${f}_deaths.csv" --losses
    python3 -IB "$p"/copper_gun_positions.py "$f.csv" "$root"/rng_buy{1,2} "${f}_guns.csv"
done
```
