# Speed of the computer players' scripts

What the Lua side of a headless AI game costs, what was done about it, what was tried and dropped, and what only a
change to Lua's C could still give. December 2026, branch `rust-perf-lua`.

## How it was measured

- **Profiles:** Classic against Classic, 2 players, Small, Hard, 45 game minutes, seeds 16, 18 and 21, EE-SIM with
  link-time optimization. Shares are of the simulation thread; one sample is 0.023%, so a line under 0.5% is good to
  about 0.1.
- **Times:** `tools/sim_time.py --pair`, both builds at the same time on the same seed. Builds from two source trees can
  differ by up to 1% by themselves: build both in one tree.
- **Same games:** every change kept decisions and per-tick checksums of seeds 2-4. The scripts read `ai.used()` and
  decide from it, so a binding's charge (its instruction count) is behaviour and must not change either.
- Builds without link-time optimization mislead: rounds 1 and 2 were timed with them (-5.2% and -3.8%), and on the next
  base round 2 showed nothing.

## What costs what

At commit `8c4a00e2f1`, before the last three changes of the table under "What was done": 4,322 samples. The computer
players are 37% of the thread:

| Part | Share |
|---|---|
| Running the scripts in the VM | 11.0% |
| Bindings (`ai.*`), without the collector | 12.6% |
| Around the scripts: the view, prices, sites, the memory check | 10.2% |
| Collecting garbage (sweeping 1.8, marking 1.2) | 3.0% |

**In the VM:** the interpreter loop 3.5, looking up short string keys 1.6, calls 1.5, the instruction count's hook 0.9,
tail calls 0.7, C calls 0.6, writing table fields 0.6, other look-ups 0.5.

**Bindings:** `ai.techs` 2.5, `ai.unit` 2.4, `ai.class` 1.5, `ai.units` 1.3, `ai.get` 1.1, `ai.move` 0.7, `ai.seen` 0.4,
`ai.reach` 0.35, `ai.epoch` 0.35, `ai.enemy_near` 0.3, `ai.wonders` 0.3, `ai.keys` 0.3.

**Around the scripts:** the check of the script's memory after each step 3.7 (every 16th step since `d69589c30b`),
writing the view 2.5, prices 0.9, the end of the view 0.35, sites 0.25.

In `ai.techs` most of the time makes the tables: of 140 samples, collecting 33, the cost tables 21, setting fields 30,
creating tables 9, reading the nodes 19, `can_produce` 5, prices 5. In `ai.unit`: of 125, pushing the record 76
(collecting 21 and interning strings 18 of them), the walk for a resource's workers 23, finding the unit 12.

## What was done

| Commit | Change |
|---|---|
| `b7778484ce` | The view is written straight into the script, with no tree of values in between |
| `ad0a45bef9` | `ai.get` looks up only the fields the script asks for |
| `ebff8308a1` | The search for enemies near a tile stops at the first one |
| `c7697813a0` | Game near a town is counted from the map's regions, not from every neutral unit |
| `7438d5ed71` | Unavailable technologies are skipped by their own flag |
| `4783ce37e8` | `each` sorts its keys in the call's own memory |
| `ea39684a83` | The memory check needs no list of open tables |
| `a561e263c8`, `66a88936fa` | The collector waits for four times the live memory instead of two and a half times |
| `92917ab86a` | A resource's workers are counted from the goals that name it |
| `0ac225c9ae` | `ai.units` and `ai.seen` test type and distance before they read a unit's other records |
| `d69589c30b` | The script's memory is checked at every 16th step, not after each: -3.7% ±0.5 processor time |
| `531c5e5228` | `ai.techs` and `ai.class` write their records' fields in batches |
| `e9a7257ff1` | The collector waits for six times the live memory; with the change before it -0.9% ±0.4 processor time |

The commit messages hold each one's effect; the last three are measured with release builds from one tree.

## What is left over 1% of the thread

- **The VM itself, 11%.** Only fewer script instructions or a change to Lua's C reduce it.
- **Collecting garbage, about 2.5%.** It follows from the records the scripts ask for. A longer pause runs into the
  limit.
- **`ai.techs`, `ai.unit`, `ai.class`:** about 1.5 to 2.5% each, and most of it makes the tables, which each call
  needs.
- **Writing the view, 2.5%**, for the same reason.
- **`ai.units` 1.3% and `ai.get` 1.1%:** no single piece in them is worth more than 0.3%.

## Tried and dropped

- **Facts nobody asked `ai.get` for** (upgraded statistics, terrain, attacker): 29,583 calls and 202,949 rows in two
  games  counted. Most facts it works out are wanted; at most 0.2% to gain.
- **Sharing `ai.unit`'s worker count between calls of a step:** 76% of the 29,459 walks could share one, about 0.3%,
  but  every order in between can change the count.
- **Ending that walk early:** not provable, since two units can share a goal.
- **Remembering tower look-ups:** no measurable gain.
- **Generational collection:** no better than the longer pause.
- **A collector pause of 1000:** it runs into the scripts' limit of 32 MB.
- **Keeping `ai.techs`' list on the Rust side** until something changes it: reading the nodes, the prices and
  `can_produce` are 29 of its 140 samples, 0.7% of the thread at most. The list depends on stock, buildings, research
  and  upgrades, and each call needs fresh tables anyway.
- **Releasing the world gate's state before waking its waiters:** the hand-over stays at 0.6% of the thread. The
  wake-up  itself is the cost.
- **Larger tables for `ai.unit`'s records:** they are made with 32 slots and never grow (81% hold 24 fields or fewer).
- **Changing the scripts** to ask `ai.techs` for less: it changes `ai.used()`, and with it decisions.

## What needs a change in Lua's C

`lua-src` is used unpatched. A patched copy needs the owner's yes, and has to save at least 3%.

- **The instruction count.** Lua calls its hook check for every instruction while a count hook is set: 0.9%. The count
  must  stay exact, since scripts read it.
- **Walking a table without looking each key up again.** `lua_next` finds the last key again by hashing. `each`,
  `ai.keys`,  the memory check and a save pay for it. Since the check runs at every 16th step this is worth little.
- **Making a record in one go.** `ai.techs`, `ai.unit` and `ai.class` build thousands of tables with the same keys. A
  function that copies a template table and fills its slots would save the hashing of keys.