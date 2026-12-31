# Which troops belong in a raid?

Take an actual 36-soldier Middle Age party. Keep its price and every
starting slot fixed. Changing the mix **can** turn a losing attack
into a winning one. Altering what Classic buys also changes which
units are ready when a raid leaves. That second effect was large.

## The field tests

[The first field](results/classic_pace_composition_lines.csv) used
group 29 from seat one on 57913 in a Pikeman production trial. Its
14 Vikings, 14 Cataphracts, seven Pikemen and one Longbow cost 3,150
resources at listed prices. The defenders had six workers plus 18,
27 or 36 troops. Try Pikemen, Knights, a mixture or Pikemen with
Basilisks. Reverse the seats. Use the Classic raid and retreat logic.
The second field changed the opposition to 24 or 36 troops. Try
archers, mounted archers, Longswords, Vikings, a line of Pikemen
and archers or a mounted group with archers. Both fields have
24 encounters per option.

| Foot and cavalry | First field cleared | Exchange | Second field cleared | Exchange |
| --- | ---: | ---: | ---: | ---: |
| Viking and Cataphract | 4 | −50,640 | 18 | +14,620 |
| Viking and Knight | 14 | −5,190 | 12 | −3,045 |
| Composite Bow and Cataphract | 13 | −20 | | |
| Composite Bow and Knight | 21 | +28,210 | | |
| Longbow and Cataphract | 19 | +18,810 | 19 | +24,530 |
| Longbow and Knight | 22 | +33,750 | 16 | +5,205 |
| Replace half of both lines | | | 20 | +19,600 |

A clear means eliminating the defending combatants with surviving
attackers. Exchange is the sum of enemy military replacement costs
less friendly military replacement costs. Workers are accounted
for separately. Blank entries were untested. See the
[second field](results/classic_pace_composition_opponents.csv).

### A prediction for mixed guards

On the first field, Longbows with Knights improved exchange in all
24 encounters. On the second, switching to Knights lost ground
against the archers. Before checking a third set of formations,
choose Longbows and keep Cataphracts if **at least half** the
guards are archers, including mounted archers. Otherwise use Knights.
These are scenario definitions. A player would only know what
it had seen and could be wrong about the proportions.

[Eight new formations](results/classic_pace_composition_mixed.csv)
had 28 or 40 guards on two fields each. They include Trebuchets with
an escort, several kinds of mounted charge and screens with bows.
For each lineup, count all 32 engagements. The last row selects
one of the two Longbow options on each field.

| Roster | Clears | Own losses | Guards killed | Workers killed | Exchange | Median gain over original |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Original | 14 | 645 | 549 | 61 | −9,870 | 0 |
| Longbows and Cataphracts | 18 | 496 | 821 | 107 | +22,775 | +630 |
| Longbows and Knights | 17 | 542 | 756 | 86 | +12,160 | +450 |
| Half of each line replaced | 22 | 501 | 817 | 115 | +19,910 | +555 |
| Cavalry by opposition | 21 | 445 | 867 | 118 | +32,050 | +950 |

The selected mix improved exchange on **31 of 32** fields.
The half change cleared one more. A price in total resources hides
the difference between food and iron for Vikings and wood and gold
for Longbows. Upgrades, training time, availability and the soldiers
who remain at home are outside this test.

### Two seats in the reserve

A typical departure can leave as few as two soldiers behind. On
[two further fields](results/classic_pace_composition_reserves.csv)
test the same 32 guard configurations by replacing the *last* two
soldiers of a line or the last seven Vikings. Keep all other slots.

| Substitution | Clears | Exchange | Better / tied / worse | Median gain |
| --- | ---: | ---: | ---: | ---: |
| None | 14 | −15,285 | | |
| Two Longbows | 16 | −5,345 | 20 / 0 / 12 | +160 |
| Two Knights | 16 | −410 | 17 / 1 / 14 | +92.5 |
| Seven Longbows | 17 | +8,045 | 26 / 0 / 6 | +320 |

Small swaps helped less consistently. Check first how often two
equally priced substitutes are really free when an attack leaves.

## Buying different soldiers

Compare each change to `f120ee0017`, with the same opponent on
each seat. The [eighteen comparisons](results/classic_pace_composition_purchases.csv)
use selected starts where the relevant line had been trained.
The first two tests share six seats and run to 130 minutes. The
last uses six other seats through minute 150. Report the mean
and median paired differences, including unchanged starts.

| Purchase rule | Changed | Military available | Exchange | Adjusted for income | Civilian deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Prefer available bows to a Viking favorite | 5 | −4.2 / −8.5 | +864 / −655 | +493 / −720 | +6.8 / +1 |
| Use an idle range for one request | 3 | −7.3 / 0 | −745 / 0 | −523 / 0 | +3.8 / 0 |
| Order Knights for unfilled Cataphract slots | 6 | −19.5 / −11.5 | −1,958 / −735 | −3,683 / −2,536 | +16.3 / +11.5 |

None of these purchasing changes is a default. Test a dispatch
decision with soldiers already available before extending the
training rules.

## Fighting after contact

Use all three observed raids from 57912 and 57913 in the
[battle runner](../../tools/classic_ai/battles/raid_contact.py).
The usual rule returns a raid when visible strength exceeds 150%
of its own. One test also withdrew a damaged party earlier when
troops close enough to fight were outmatched after applying
weapon damage and reload. A second omitted this strength check.
A third rechecked the 150% condition with damage factors and
reload, allowing the force to stay if the revised comparison
was favorable. Any armed building kept the original withdrawal
in this third test.

Each row compares 72 pairs with matching deployments. Count
military exchange over all 72. The last column is the median
paired change among the different orders. The first field puts
the return point close to contact. The others give survivors
18 additional tiles of ground to cross. The last row uses fresh
fields, infantry and mixed guards with or without siege.

| Decision | Changes | Own losses | Workers killed | Exchange | Changed median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier, near | 12 | 1,426 → 1,432 | 181 → 169 | −41,215 → −41,145 | 0 |
| Earlier, far | 12 | 1,321 → 1,341 | 150 → 138 | −56,035 → −64,440 | −247.5 |
| Remove check | 40 | 1,321 → 1,487 | 150 → 204 | −56,035 → −57,985 | +30 |
| Recheck strength | 12 | 1,321 → 1,335 | 150 → 177 | −56,035 → −54,605 | +145 |
| Recheck, new guards | 23 | 1,377 → 1,401 | 102 → 133 | −46,220 → −39,700 | +260 |

In the [paired battles](results/classic_pace_composition_withdrawals.csv)
postponing a retreat often traded soldiers for extra time at
the mine. The last 23 changes had 14 better exchanges, four ties
and five worse ones. A complete removal was much more costly.

## Reproduction

Use [the simulator setup](CLASSIC_BATTLES.md) and the PGO executable
with SHA-256 starting `aa654b35d77b`. Keep the time limit at
180 seconds. Use no panel flag for the first formation test and
repeat with `--extended`, `--mixed` and `--reserve`. Use a new output
directory for each.

```sh
b=tools/classic_ai/battles
python3 -IB "$b/raid_rosters.py" "$out.json" --mixed
python3 -IB "$b/run.py" "$out" --exe "$exe" --data "$data" --seconds 180 --jobs 1 --replay "$out.json"
python3 -IB "$b/raid_rosters.py" "$out.csv" --mixed --score "$out"
```

The [early retreat](../../tools/classic_ai/pilots/recovery/raid-earlier.patch),
[removed check](../../tools/classic_ai/pilots/recovery/raid-ignore.patch)
and [reload comparison](../../tools/classic_ai/pilots/recovery/raid-reload.patch)
apply individually with `git apply -p0` in separate checkouts of
`675c534a40`. Use the unchanged runner checkout above. Pass the
patched file as `--trial-groups`. Add `--remote` for the long return
and `--artillery` for the final field to both calls of the schedule
tool. Score the removed check with `--hold` and the recheck with
`--defer`. Omit both flags for an earlier withdrawal.

```sh
python3 -IB "$b/raid_contact.py" "$out.json" --remote --artillery
python3 -IB "$b/run.py" "$out" --exe "$exe" --data "$data" --seconds 180 --jobs 1 --replay "$out.json" --trial-groups "$trial/data/ai/lib/groups.lua"
python3 -IB "$b/raid_contact.py" "$out.csv" --remote --artillery --defer --score "$out"
```

The [favorite](../../tools/classic_ai/pilots/recovery/trial-favorite-bow.patch),
[spare range](../../tools/classic_ai/pilots/recovery/trial-spare-range.patch)
and [Knight](../../tools/classic_ai/pilots/recovery/trial-knight.patch)
tests apply separately to `f120ee0017` with the same patch command.
Use the seeds and seats in the purchases table and `e14da131e0` as
the opponent.
