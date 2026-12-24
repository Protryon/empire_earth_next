# Forward towers, repair and reinforcement

[Game four](CLASSIC_GAME_4_WALLS.md) put a row of towers three to
four tiles outside a diagonal wall, toward the enemy. The towers
could engage the incoming force before it reached the gate. The
player also repaired them. We tested those choices separately.

## Placement

Classic already looked for towers near gates. On 1716 changing
only the final site of a gate request left the game unchanged. A
tower order could already have gone to the coast or to a resource
crew before that search ran.

From Copper onward, `outerpost` lets a general tower request cover a
nearby, uncovered gate. It keeps orders for a particular crew intact.
It also adjusts a gate site that would land on the home side. The trial
spends no additional tower allowance. It excludes deathmatch, islands
and planets.

* Find a built gate within 30 tiles of town. Infer a straight or diagonal
  wall from at least two nearby wall or gate pieces. Skip ties.
* Require a known enemy town on the far side. Try the far side of the
  wall a few tiles off the gate's road, still within tower layout range.
* Reject another tower within three tiles, a visible armed enemy within
  seven, or a remembered armed building within ten. Require a reachable
  site and a legal footprint with a margin. Retain the old search if
  these tests fail.

The independent `screenwall` overlay keeps the placement decision
and logs `fort.face` without the minute surveys. The experiment
remains separate from the live policy pending the paired comparison on
1793–1808. See the [trial recipes](CLASSIC_ROLL_DEVELOPMENT.md#gate-and-factory-observations).

## What changed at the wall

Run Classic against Classic from Prehistoric on the mining build.
Use the same seat and Copper draw count in each pair. The original
eight maps were chosen for gate activity. The following eight were
new. Keep games with no order change. The observer must reproduce the
unmodified commands and simulation ticks.

| Set | Gate locations covered, control → trial | Covered from outside | Guard tower kills near wall | All guard tower kills |
| --- | ---: | ---: | ---: | ---: |
| Original eight | 91/1,175 → 278/1,157 | 0 → 187 | 36 → 60 | 276 → 286 |
| Original eight with both draws | 243/2,009 → 627/1,866 | 0 → 451 | 122 → 178 | 562 → 654 |
| New eight | 215/478 → 315/483 | 0 → 226 | 199 → 182 | 755 → 677 |

Each minute sample counts a gate order's position once if a built
tower's **actual weapon range** reaches it. The same gate contributes
repeated observations. A gate can span several tiles or subsequently
fall. These counts describe coverage at the site, including time
after a loss. A near kill means the victim fell within 12 tiles of a
previously gated wall segment. Any friendly guard tower can score it.

On the ordinary draw there were 18 accepted forward tower starts on
16 maps. Eleven were confirmed complete before the common cutoff,
five were lost unfinished and two lacked confirmation. The forward
towers themselves accounted for 43 kills by exact ID. No assigned
builder or repairer died in the first two minutes recorded by the
crew check. A rebuilt tower gets a new ID.

## Strategic results

The lead is deposited resources less replacement costs relative to
the opponent, measured at the last common sample through 150 minutes.
The table gives the change from the matching control. Average offsets
within a map before comparing maps. The last column removes the single
most favorable map. The overlapping rows answer different questions.

| Set | Orders changed | Mean | Median map | Mean without best |
| --- | ---: | ---: | ---: | ---: |
| Original eight | 5/8 | +4,093 | +734 | +2,550 |
| Original eight, offsets 0 and 5 | 9/16 | +930 | +282 | −1,464 |
| New eight | 2/8 | +4,040 | 0 | −581 |
| All 16, offset 0 | 7/16 | +4,066 | 0 | +1,912 |

In the first eight, the trial lost 17 fewer buildings in the first
20 minutes after the order, clipped to the common clock. By the end
it had suffered four more worker combat deaths and inflicted 54 more.
Including the second draw changes those differences to 61 more and
seven more respectively. The placement changes coverage reliably when
used. The effect on the whole economy is much less certain. Check the
cost of leaving the former resource site uncovered.

## Repair and a second tower

Use the seven maps with an actual forward order on the ordinary draw.
The control here is `outerpost`. Each alternative was tried separately.

* `mend` sends one idle citizen or gatherer from within 12 tiles to a
  gate tower below 90% health with no visible armed enemy within five
  or known armed building within ten. Wait at least 45 seconds after
  an accepted repair. On 1716 tower 16780710 at (57, 57) began at
  1,064/1,750 HP when the first extra order arrived. Its kills went
  from five to twelve. It survived only 2.85 seconds longer. That game
  finished +15,045 with 37 fewer worker deaths. The other changed
  game, 1778, finished −31,033 with 29 more. The other five matched.
* `wing` records a damaged forward tower below 80% health for up to
  three minutes. Try to build another three to six tiles away with
  a nearby worker. Allow ten minutes between orders. Only 1778
  changed. The second tower finished, scored four kills and fell.
  The final lead change was −9,252. One case gives little information
  about the value of reinforcing a busy entrance.

Keep the repair and reinforcement trials out of the placement
comparison. The next practical question is whether these towers
actually deny an escorted approach. The [siege production tests](CLASSIC_SIEGE_PRODUCTION.md)
reverse the seats on the identical starts.

## Evidence

The [initial](results/classic_gate_initial.csv),
[repeated](results/classic_gate_draws.csv) and
[new](results/classic_gate_fresh.csv) games include both seats' losses
and production. See the [two-draw](results/classic_gate_repeat_totals.csv)
and [ordinary](results/classic_gate_ordinary_totals.csv) comparisons.
Check each [initial order](results/classic_gate_orders.csv) and
[new order](results/classic_gate_orders_new.csv) against the
[original](results/classic_gate_sites.csv) and
[new tower IDs](results/classic_gate_sites_new.csv).

For repairs see the [paired games](results/classic_gate_repair.csv),
[orders](results/classic_gate_repair_events.csv) and
[tower histories](results/classic_gate_repair_posts.csv). For a second
tower see the [paired games](results/classic_gate_wing.csv),
[order](results/classic_gate_wing_events.csv) and
[tower histories](results/classic_gate_wing_posts.csv).
