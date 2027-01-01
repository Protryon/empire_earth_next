# Catapults against catapults

Blue can now leave town with the [guns and an escort](CLASSIC_SIEGE_ESCORTS.md).
How much does it matter if the other army has longer range? Is a change
of target enough to save the battery?

## Range with the same troops

Start with Classic at `6b07a2c050`. Use the PGO simulator
`aa654b35d77b` and the [battle harness](CLASSIC_BATTLES.md). For each seed
make two meeting engagements and two approaches to defended towers.
Both armies attack in the field. At the fort the defenders hold and
have two Bronze guard towers. The attacker always has four Catapults
and 20 Phalanxes. Each defense has two or four Catapults, plus 20
soldiers split between Phalanxes and bowmen. Hold the troops, positions
and orders fixed within a comparison. Swap which player slot commands
the attacker. The two slots can act at different times.

For each side use zero, one or two paid range upgrades. Play all nine
combinations with each formation. Two seeds, four setups and two seats
give 16 starting positions and 144 fights. These are repeated trials
on a few formations. Treat the two settings separately. Towers and
defensive orders change together, as can the ground and escorts.

* Use Bronze with the Deathmatch stock and the same economic civilization
  for both players. Both have ordinary sight. The fixture supplies the
  armies. It uses normal research costs and queues.
* The first order spends 100 wood and 100 gold. The second spends
  another 201 of each. Research takes 60 then 75 game seconds. Both
  sides wait until their first step at or after second 140. The run
  stops at second 365.
* Reject refusals, wrong owners, incorrect balances or counts, and
  unverified ranges at release. Check **every gun** on its own side
  against 7, 8.05 or 9.1 tiles. No purchase is required for base
  range. Check both sides even when neither side buys range.

[First 144 encounters](results/classic_pace_counter_range.csv).
Each row below pools the three opposing range levels. A clear requires
destroying all defenders, including the towers, with survivors. Exchange
is enemy military list price destroyed less our military price lost.
Show the mean and median per encounter before charging for research.
Gun losses and tower kills are totals.

| Fight | Attack range | Clears / 24 | Guns lost | Enemy guns lost | Towers down | Mean exchange | Median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Field | 7 | 15 | 44 | 43 | — | +169 | +645 |
| Field | 8.05 | 15 | 41 | 44 | — | +130 | +780 |
| Field | 9.1 | 14 | 48 | 48 | — | +42 | +555 |
| Fort | 7 | 10 | 66 | 32 | 21 | −434 | −610 |
| Fort | 8.05 | 10 | 60 | 38 | 21 | −279 | −230 |
| Fort | 9.1 | 14 | 44 | 46 | 29 | +132 | +500 |

Pair each upgraded attack with its own base-range attack at the same
opposing range. At the fort, full range improves military exchange in
17 pairs, harms it in six and ties once. The mean gain is 566 and the
median gain is 360. Count destroyed towers and charge all 602 resources
to this fight, and those gains become **+23 mean and −242 median**.
A battery may fight several times after a single purchase. In the field,
the corresponding military gains are −127 and −65 before the charge.
The town also needs the gold for other orders. Leave the spending
decision unchanged while testing the choice of target.

## Reproduce

From the repository root, use an empty output directory on disk.

```sh
python3 -IB tools/classic_ai/battles/run.py build/sim/counterbattery \
    --data build/data-root --exe "$EE_SIM" --jobs 1 \
    --suite counterbattery --seeds 5879 5880 --both-seats --seconds 365
```

The [scenarios](../../tools/classic_ai/battles/scenarios.py) store
`gun_levels` in attacker, defender order even on a seat swap. Old
case files omit the field. The [score](../../tools/classic_ai/battles/score.py)
counts direct damage between the two gun rosters as counterfire.
`military_net` excludes structures, `total_net` includes them and
`net_after_research` also subtracts attack research and adds defense
research. Damage, lost units and the prices paid remain separate.
A matching initial hash checks the formation. The fight hash checks
a replay of the same decisions.
