# A bow line behind spears

On 3886 the [new guard weights](CLASSIC_RELIEF_POSTS.md) helped
the first defense. Then Middle Ages Pikemen and Dark Age Pilum
killed 80 of the 90 military units lost to an identifiable attacker
between minutes 130 and 145. The defenders lost 68 Phalanxes and
14 Cataphracts. Which replacement could hold this ground?

## Same recommendation, different weapon

Both attackers give their first counter vote to kind 24. A
[Composite Bow and a Crossbow](../../data/db/dbobjects.csv) both
qualify. The Crossbow has a [1,200% family modifier](../../data/db/dbfamily.csv)
against both of those infantry classes, 40 attack and a ten-second
reload. A Composite Bow has 13 attack and reloads in two seconds.
The price of one Crossbow comes close to paying for three Composite
Bows. The defensible formation depends on how the fight unfolds.
The counter table identifies candidates. Compare the actual weapon
and the whole formation before setting the purchase order.

## Open-field results

We ran 192 exploratory battles and 768 more on fresh seeds.
[The records](results/classic_spear_support.csv) include both.
Each cell below counts **defensive wins in 16 encounters** in the
second set. Each side can spend 1,680. The last three columns show
the change in attacking troops. All defenders use Dark Age classes.

| Defenders | 28 Phalanxes | 14 Phalanxes and 12 Pilum | 14 Cataphracts | 28 Pikemen | 14 Pikemen and 12 Pilum | 14 Knights |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 28 Phalanxes | 9 | 0 | 16 | 0 | 0 | 0 |
| 14 Phalanxes, 7 Cataphracts | 0 | 0 | 16 | 0 | 0 | 0 |
| 14 Phalanxes, 12 Composite Bows | 16 | 16 | 15 | 1 | 16 | 16 |
| 14 Phalanxes, 8 Chariot Archers | 16 | 16 | 13 | 0 | 15 | 4 |
| 14 Phalanxes, 4 Crossbows | 14 | 1 | 2 | 0 | 0 | 0 |
| 24 Composite Bows | 16 | 16 | 0 | 16 | 16 | 16 |
| 16 Chariot Archers | 16 | 16 | 0 | 13 | 16 | 12 |
| 8 Crossbows | 13 | 9 | 0 | 9 | 5 | 0 |

The two Crossbow armies leave 40 and 80 unspent respectively.
Cataphracts have six points of arrow armor and 440 hit points.
Knights have zero and 400. The pure Composite Bow line beat
the later cavalry in all 16 trials but never beat the earlier
cavalry. With Phalanxes shielding them, those bows won **47 of
48** same-age tests. Military exchange for the defenders averaged
+1,020 with a median of +1,020. For Phalanxes and Cataphracts the
corresponding values were −139 and −720. All three challenges
have equal weight in this test. Live opponents field other armies.

## Reproduce

[Generate the rosters](../../tools/classic_ai/battles/spear_support.py)
using seeds 3930–3931 for the first panel and 3932–3939 for
confirmation. Use the [battle runner](../../tools/classic_ai/battles/run.py)
and the split PGO simulator with scripts at `7fff29b408`.

```sh
b=tools/classic_ai/battles
python3 -IB "$b/spear_support.py" "$out.json" --seeds {3932..3939}
python3 -IB "$b/run.py" "$out" --exe "$exe" --data "$fixtures" --jobs 5 \
  --replay "$out.json" --seconds 180 --trial-groups data/ai/lib/groups.lua
```

These are open Plains engagements. The moving side uses Classic's
attack orders. The stationary side holds using the runner's
`defend` order. Each map runs both seats. All formations in a given
map, epoch and seat played at the same reported site. The runner
uses one shared starting epoch per battle. In the second half it
spawns the earlier classes with both sides starting in Middle Ages.
It tests weapon matchups, without recreating an entire age gap in
research, resources or production capacity. A defensive win is
`outcome=lost` from the attacker's perspective. Negate
`military_net` to obtain the defender's exchange.
