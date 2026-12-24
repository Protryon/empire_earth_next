# Replacing soldiers while the AI saves for an age

[Game four](CLASSIC_GAME_4.md) exposed two separate problems. The army
gave up troops to a distant construction site, then there was a long
gap before replacements. This test asks whether a single allowance
for replacements can keep up with losses. **It bought time in some
positions. It did not keep a force in the field consistently.**

The [follow-up](CLASSIC_REARM.md) varies the size and timing of
the budget, then checks the field army before either AI pays for
the next age.

## Within the same game

Start from Prehistoric with Classic on both sides. Use the
[earlier mining release](CLASSIC_MINING_LIVE.md) and draws set to
zero on 1713–20, testing the usual mixed seats. End the main comparison
at the last shared sample up to 150 minutes. Use actual outcomes when
available. Replay a one-sided timeout to 300 minutes with checks on the
full original tick and event history.

From Copper, `oneguard` records the army when the AI starts saving.
If it started at 16 or more, falls below half even with troops in
production and an age resource is still more than two income periods
short, spend up to one income period on land fighters. This uses
the existing training requests, idle producers and live prices,
and keeps enough food to replace two workers. The allowance does
not refill during the advance.

Four maps had no intervention. In the other four, 26 training orders
were charged to this allowance over seven budgets. A new receipt can
take the place of another purchase. Here is the change in **all**
orders and outcomes since the first differing command, summed over
those four pairs. The troop order column excludes citizens, fishing
and the three temple classes. Army size uses the regular economy
sample, broader than the armed land count used to trigger the rule.

| Time since change | Troop orders | Temple orders | Ages paid | Army at last sample | Own worker deaths | Enemy worker deaths | Own deposits | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 min | +7 | 0 | 0 | +12 | +5 | 0 | −120 | +360 |
| 10 min | +10 | +4 | 0 | −14 | −8 | +1 | −1,290 | −715 |
| 20 min | −60 | +5 | −1 | −60 | −4 | −2 | +3,565 | −2,985 |

The receipt and death clocks include the first changed command and
exclude the end of each window. Only integrate army and worker time
between actual samples inside the window. Each side of a comparison
must cover the same period. Report the duration alongside the sample
coverage in the [short windows](results/classic_pressure_after.csv).
Military exchange is enemy military cost lost less own military cost
lost. The other side can keep its army while losing more resources.

## What happened after the first purchases

| Map | Change in deposit lead after losses | Change in own citizen combat deaths | Outcome |
| --- | ---: | ---: | --- |
| 1715 | +15,036 | −48 | Both capped |
| 1716 | −34,355 | +17 | Both capped |
| 1717 | −57,352 | +185 | Both capped |
| 1718 | +27,943 | −123 | Both lost. The longer game extended past 150 minutes. |

Over all eight the mean change in lead was −6,091 and the median
was zero. The aggregate military exchange improved by 7,330. The
lead before removing the most favorable map was −48,728 in total.
The mean without that map was −10,953. Map 1717 alone accounts for
more than the entire deficit. This made it a good place to look
for a second failure.

On 1717 the first extra spearman was paid at 4,185,550 ms. At
5,009,390 ms the AI lost its last six assigned gold gatherers.
A general rule that relaxes savings when a needed resource has
no crew let 22 orders through in one update. Four Priests and
one Prophet consumed 700 of the 899 gold. The AI had four gold
left after the other purchases and never reached Bronze.

Hold the replacement policy fixed and change the training rule only
when a needed metal has no crew and the order would spend savings.
The first difference on 1717 was at that exact update in all three
tests. These are results on this map only, at the same sample.

| Orders allowed out of savings | Bronze at | Workers | Army | Enemy army | Worker combat deaths |
| --- | ---: | ---: | ---: | ---: | ---: |
| Existing release | Never | 8 | 1 | 129 | 253 |
| Idle land fighters only (`standpay`) | 113:26 | 64 | 0 | 135 | 162 |
| Orders using other resources (`drypay`) | 116:23 | 97 | 4 | 237 | 87 |
| All except Priests, Prophets and Emissaries (`faithpay`) | 116:12 | 56 | 0 | 239 | 135 |

Workers retain their own rules in all three. All three restored
Bronze here. None restored the army. They also changed purchases
on three other maps, including one where spending the savings
immediately helped the original defenders.

| Change from `oneguard` over eight maps | Mean lead change | Median | Mean dropping best map | Own citizen deaths | Own army | Enemy army | Military exchange |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `standpay` | −4,087 | 0 | −4,913 | +117 | −32 | +43 | −4,965 |
| `drypay` | −642 | 0 | −3,886 | +31 | −5 | +91 | +1,420 |
| `faithpay` | +866 | 0 | −1,370 | −78 | −27 | +141 | −13,110 |

Counts and costs in the last four columns are totals. Keep the
original and experimental results together in the
[paired games](results/classic_pressure_finished.csv). A timeout
can have a different final result if another comparison needed
an extension. The earlier sample remains untouched. The single
additional check of 1720 at draw 5 is outside these tables.
There the replacement rule won at about 296 minutes and the
original was still unresolved at 300. Neither side had won at 150.

## Next test and reproduction

Keep the individual ideas separate. Test sustained replacement
against actual deposits from Bronze, check whether a worker is
still at a site before sending troops, and count conversions by
ownership transfer. Restoring Bronze after a raid matters, even
when that change alone cannot fix a defense.

Use [the pilot recipes](CLASSIC_ROLL_DEVELOPMENT.md#replacement-from-delivered-resources)
with the fixed AI and the same executable for both sides. Each
`bank` contains `rng<name>00/<seed>`. The second set below changes
only the release decision and therefore uses `oneguard` as its
reference. For an unequal time limit the output `plan` lists which
runs need the longer check.

```bash
p=tools/classic_ai/pilots/recovery
for name in oneguard standpay drypay faithpay
do
    ref=oneguard
    if [ "$name" = oneguard ]; then ref=home; fi
    python3 -I "$p"/copper_frontier.py "$bank" "$name" "$name" {1713..1720}
    python3 -I "$p"/copper_after.py "$bank" "$name"/games.csv "$name" \
        --reference "$ref" > "$name"/after.csv
done
```
