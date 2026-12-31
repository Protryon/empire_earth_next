# When an order to defend a farm lasts one second

On the [tower replay](CLASSIC_PRESSURE_FINISH.md), a group of 20
received a defense order at (71, 41). After 1.026 seconds the game
restored its original rally point. An engagement was still in
progress, and four citizens died within twelve tiles of the post
in the two minutes after dispatch. This is an order history. It
does not show that the soldiers had time to get there or that
they could have saved all four workers.

## How often does the order change

Screen the 21 completed mirrors of the range study at the time of
selection, seeds 59101–59120 and 59122. Keep the [published safety
checks](CLASSIC_WORKER_RELIEF.md). Of 312 relief assignments, 289
used a formation still waiting for replacements. In 69 of those,
its original rally was restored in under ten seconds. The same
alarm continued at least 26 seconds past the return or was still
active at the end of the observation. The number of nearby civilian
deaths in the next two minutes was positive in 55 of the 69 windows.
A window can include another alarm. These counts measure exposure,
not avoidable losses.

The defender normally acts within twelve tiles of the post. The
dispatch check kept it there only if the latest alarm was within
**six**. Two farms in the same defended area can be farther apart.
A changed alarm can also indicate a more serious attack on the
core, a dangerous route or new tower fire.

## Diagnostic and comparison

Lock all 14 qualifying seats with a short assignment started by
minute 95. Check which condition ended the assignment. Require the
diagnostic run to reproduce all commands and population samples
through minute 105. Keep the original result for every seat, even
if a change moves the first return before the selected one.

Compare `0fb30ca3ee` with `973d991d80` on those seats, with
the same opponent, starts and PGO engine. The rule only keeps a
patrol for a second hit within its existing defense radius. It
does not enlarge that radius or move the post. Keep the checks
for home threats, armed ships, buildings, unsafe routes and the
alarm expiring. Compare the first differing defense decision,
then losses within twelve tiles, losses across the map and the
military cost on both sides over two and ten minutes. Include
the resources used and both measures of exchange at the common
cutoff. Also check whether defending the farm delayed a more
urgent response in the town.

[Screened orders](results/classic_pace_same_post_screen.csv)
