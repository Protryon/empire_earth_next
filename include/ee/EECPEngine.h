// The computer player's engine, chosen per computer seat (docs/AI_LUA_PLAN.md §5 S0, "AI manifest"). New in this
// port (no original address). The manifest, the choices, the resolve, the folder's hash and the log are Rust's
// (ee_game cp_engine.rs, since the game's leaves round 1); the seats' functions are Rust (ee_game ai_host.rs).
//
// The lobby's choices for a computer slot (EEGameOptionsPlayer::mEngine, an index; the EEMPlayerInformation field
// kPlayerInfoEngine carries it to every peer): 0 Classic (the manifest's "classic" AI), 1 random, 2 + k the AI
// manifest's entry k
// (Data/ai/ais.json, in file order). The manifest is read once per process (EE_AI_SCRIPTS's folder first, TEST
// ONLY); a missing or unreadable file leaves just classic and random, a bad entry is skipped with a log line.
// EEGameState::Create resolves random at the game's start from the game's random seed and the slot (the same on every
// peer) and gives the computer player its AI's id (EECPNextState::mAI), whose manifest entry names the Lua script.
// Every computer player runs a Lua AI (the C++ classic's decisions were deleted: stage 5, AI_RESEARCH §8.90). A player
// given no AI (a scenario's, a saved game's from before 0.251) plays the manifest's "classic" AI; a seat whose AI is
// missing or does not load stands idle (a log line says why). Saved games keep the engine (EEPPlayerHelper,
// from save version 0.251) and the AI's id (from 0.253; older saves' next seats are the manifest's "boom").
// TEST ONLY: EE_AI_ENGINE in the environment overrides the lobby: one choice for every computer player, or a comma
// list taken in turn by player id from player 1 (the human slot), as EE_AI_PERSONALITY; its names are classic,
// random, an AI's id, or next (the manifest's first entry).
//
#ifndef EE_EECPENGINE_H
#define EE_EECPENGINE_H

#include "rust/game/cp_engine.h"

#endif
