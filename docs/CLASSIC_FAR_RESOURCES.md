# Classic: looking farther for resources

Classic used to leave a start with no safe food stuck in the Prehistoric. Its food finders only take forage patches and game in the active resource centres, inside the claim and within six drop-off distances of the town. All of them skip a source with armed enemies nearby. When nothing passed, the citizens wanted on food were given to the wood. During the spear opening the idle citizens never explore, and the dog that does explore costs food. A seat whose only known patch was near an enemy, or whose food lay beyond the claim, therefore cut wood for the whole game. It trained no citizens and built nothing.

## The change

- `R.find_far_target` (resource.lua) runs after the usual finders have left a resource wanted. It looks at every explored unit of that resource, nearest the town first, within a radius that starts at 36 tiles and grows by 12 tiles after each pass that finds nothing, up to the whole explored map. It applies the same safety tests as before: no enemy near, no danger zone, no tower risk, room for another worker, reachable. For food it takes forage bushes and game that does not fight back. It does not take fish.
- Food, wood, stone, gold and iron all use it (econ.lua `far`). Once the usual finders serve the resource again, the radius returns to 36.
- A far forage patch or mine gets its drop site from the existing `settlement_for`, as for any gatherer whose resource has no drop site within the drop-off distance.
- If the far search finds nothing for a wanted resource, one idle citizen explores (`explore_for`), in the spear opening too. That citizen keeps exploring, instead of being sent to the wood, until something safe is found.

## Reproduce

Seven Classic seats on Earth, size 2, Medium, `181=#1` resources, no cheats, 25 minutes:

```sh
ee-sim --seed 160 --ai 6 --map-size '#2' --map-type Earth --difficulty Medium \
  --engine classic_lua,classic_lua,classic_lua,classic_lua,classic_lua,classic_lua \
  --lobby 181=#1 --keep-human --cheats none --personality balanced \
  --game-seconds 1500 --sample-seconds 30 --ai-trace --data TREE
```

With seed 160 and seed 162, player 7 had nine citizens on wood and none on food for the first ten minutes (`classic_lua t=600 ... gat=0/0/9/0/0/0`). Citizens at 25 minutes, before → after:

| Seed | Before | After |
|---|---|---|
| 160 | p6 21, p7 15 | p6 32, p7 27 |
| 161 | all 31-33 | all 31-33 |
| 162 | p7 17 | p7 34 |
| 163 | p2 19, p4 32, p5 21 | p2 30, p4 21, p5 32 |
| 8611 | all 30-32 | all 30-35 |

The seats fight each other, so single seats vary. On seed 163 player 4 ended with fewer citizens after the change.

After the change, player 7 on seeds 160 and 162 had eight gatherers on food by minute five. On seed 8611 the same map was played again with players 4 and 7 on the classic personality and every cheat (`--set "gameoptions.difficulties.medium.ai_cheats=[cost, reveal, epochs, extra, popband, catchup, retire]" --cheats none/none/none/all/none/none/all`). There, player 6 had seven gatherers on food at minute three instead of none, and 23 citizens at minute 24 instead of 16.

`lua tools/classic_ai/far_tests.lua` checks the search, the radius, the exploring citizen and the hand-over to gathering.
