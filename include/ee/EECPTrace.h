// The computer-player decision trace and the cheat switches (docs/AI_RESEARCH.md §5, stage 0). New in this port
// (no original address).
//
// Trace: EE_AI_TRACE=1 in the environment turns it on. Each AI decision is one debug string (ESDebugOut):
//   EE-AI <game ms> p<player> <manager> <event> key=value ... | f=<food> w=<wood> s=<stone> g=<gold> i=<iron>
// The lines hold no pointers and no wall-clock values, so two runs of the same seeded game must print the same
// lines (tools/harness/ai_trace.py compare). The AI's real-time cost goes into separate "EE-AIPROF" lines, which
// the comparison skips. Off, every trace site costs one bool test.
//
// Cheats: the game's difficulty sets which computer-player cheats stay on (gameoptions.yaml `ai_cheats`,
// ee/EERules.h EEAICheat; none by default, the original kept every one: a cheat test needs a gameoptions.yaml whose
// difficulty lists them). TEST ONLY: EE_AI_CHEATS in the environment narrows
// that further to the cheats it names, comma separated ("none": every one off; unset or "all": no change); sets
// separated by '/' are taken in turn by player id from player 1 (the human slot), as EE_AI_PERSONALITY: with two
// computer players (p2, p3), "none/all" makes p2 cheat and p3 honest. An
// environment variable is per machine, so peers of a multiplayer game with different values would desync.
#ifndef EE_EECPTRACE_H
#define EE_EECPTRACE_H

#include <stdio.h>
#include "ee/EERules.h"
#include "rust/sim/ai.h"   // ee_ai_new_game, ee_ai_out_of_synch_checksum (next_trace.rs)

// Port (player/tech round 7): the trace's flags (ee_ai_trace_on), its lines (ee_ai_trace_out), the out-of-synch dump
// (ee_ai_out_of_synch_dump, EE-SIM's), the personality (aipersonalities.yaml; TEST ONLY EE_AI_PERSONALITY), the
// experiments (TEST ONLY EE_AI_EXP: ee_ai_experiment(player id, "a")) and the cheats are Rust's (ee_ai personality.rs,
// trace_line.rs, next_trace.rs); EECPTrace.cpp went.

#endif
