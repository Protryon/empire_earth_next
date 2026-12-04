// EEPlayer.cpp: out-of-line harness hook (HARNESS_HOOKS) and layout_gen.py record-layout anchor.
#include <new>
#include <windows.h>
#include "rust/game/gamecpp.h"

#include "lle/LowLevelEngine.h"

#include "ee/EEPlayer.h"
#include "ee/EmpireEarth.h"
#include "ee/EEWorld.h"
#include "ee/EEUnit.h"
#include "ee/EEMap.h"
#include "ee/EEButtonObject.h"
#include "ee/EEUserInterface.h"
#include "ee/EEPhysics.h"
#include "ee/EECPBehavior.h"
#include "rust/sim/cp.h"
static_assert(sizeof(EeCpBehavior) == sizeof(EECPBehavior), "ee_sim::cp::init reads gCPBehaviors as EeCpBehavior");
#include "ee/EEUnitSetManager.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "rust/game/tech_tree.h"
#include "ee/EEStringIDs.h"

// Kept out of line for tools/build.py HARNESS_HOOKS (tools/harness/no_human_defeat.py).
void EEPlayer::SetGameResult(long inState)
{
    ee_units_player_rest(this, EE_UNITS_PLAYER_REST_SET_GAME_RESULT, 0, inState, 0);
}

static_assert(!std::is_polymorphic<EEPlayer>::value,
              "player/tech round 9: the players have no vtable (the kind is a record)");
static_assert(offsetof(EEPlayer, mKind) == 0, "ee_sim units player_kind.rs reads the kind at offset 0");
