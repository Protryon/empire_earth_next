# Scenario messages in a game with several people

Branch `rust-dialog-queue`. **Parked: a draft that has not been compiled or tested.** Nothing of it is on `rust`.

## The fault

An effect of a scenario can wait until the dialogue is over. Today each machine asks its own screen, so the answer comes at a different tick on each: when its player reads faster, closes the message, or never gets it because it is for another player. From there on the games are different.

## What the user decided

- In a game with several people a message lasts the same game time on every machine. The host sets the length of spoken ones.
- Skipping a cinematic is the host's, for everybody. Another lane has that part. It starts from 72634a1503 (branch `rust-dialog-order`).

What follows from it:

- Every machine keeps the same queue, and shows a message only to the player it is for.
- The length is the host's length of the voice, or without a voice the duration that the scenario writes. A short duration can cut a text that still scrolls.
- Closing a message hides it on that machine only.
- Single player stays as it is.
- Builds with and without this must not play together. The LAN and Internet lobbies already compare the commit of the build (`BuildIdentity`), so they do not.

## In the draft

| Part | Where |
|---|---|
| The rules: who a message is for, how long it lasts, what a save keeps | `ee_sim::scenario::shared_messages` |
| Every machine evaluates and queues each message once | `scenario/effect.rs`, `media_effects.rs` |
| The ticks end the message; one for other players is passed over | `scenario/round.rs`, `cinematic.rs` |
| `VoiceLengths` (0xb1), the host's order with the lengths | `message_ids.rs`, `netmsg/`; sent in `gamecpp/message.rs` when all have loaded |
| Measuring the voices | `gamecpp/scenario_host.rs`, `startup.rs` |
| Save version 0.304 | `save_versions.rs`, `units/world_save.rs`, `units/native_roster.rs`, `gamecpp/persist_world.rs` |

## Missing

1. `World::begin_scenario_messages` is not called yet. It belongs in `start_game` (`gamecpp/world.rs`), after the scenario's manager is installed, with `net::global().is_multiplayer()`. Without the call nothing changes.
2. A test that only the host's `VoiceLengths` counts. `players_send` (`netmsg/session.rs`) refuses it from the others because it does not name it.
3. To check: whether the order reaches every machine before the first tick, also when the host has a voice file that another machine lacks, and with more voices than one message holds.
4. The first compile, and tests: the queue and the end of a message in `tests/standalone_round.rs`, the order's bytes, a save before and after 0.304.
5. The proof: two LAN scenarios with a message that an effect waits for, one for a single player and one for all. Before: the checksums part. After: equal, also from a save of that game. Then single player unchanged on the seeds and the campaign scenarios.
6. The LAN runs need the repair of `rust-lan-scenario-start` first: without it a scenario with a person in a computer player's seat ends itself at the first tick.

A question for the user: a least duration by the number of letters, so that a short one cuts no text. Not built.
