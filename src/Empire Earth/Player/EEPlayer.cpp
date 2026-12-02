// C:\EEX\Empire Earth\Player\EEPlayer.cpp (__FILE__ 0x165cfa). The player: 0x161825..0x16d346 (the class static keys'
// init chains first, then EEWUnitsOffMapInfo, EEPlayer in definition order, the selected-group and functor helpers it
// defines, and its template COMDATs). Unit flags: the exe's module set. Data: the vtable 0x4429e0.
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
#include "ee/EECivPowersManager.h"
#include "ee/EECPBehavior.h"
#include "rust/sim/cp.h"
static_assert(sizeof(EeCpBehavior) == sizeof(EECPBehavior), "ee_sim::cp::init reads gCPBehaviors as EeCpBehavior");
#include "ee/EEUnitSetManager.h"
#include "ee/EEGameVariant.h"
#include "ee/EEUIManager.h"
#include "ee/EEUIFMainGame.h"
#include "rust/game/tech_tree.h"
#include "ee/EEStringIDs.h"

// Sets the player's game result; a new victory or defeat of another player is announced in the chat log
// (the chat log's line of a player's victory or defeat: player_rest.rs announce_result). Out of line: the harness
// hooks its entry (tools/build.py HARNESS_HOOKS, tools/harness/no_human_defeat.py)
void EEPlayer::SetGameResult(long inState)
{
    ee_units_player_rest(this, EE_UNITS_PLAYER_REST_SET_GAME_RESULT, 0, inState, 0);   // player_rest.rs
}

// the class forwarders' upgrade of a unit class: NULL past the classes or without one
static EEUnitStats* EEPlayerClassStats(EEPlayer* inPlayer, unsigned long inUnitClass)
{
    return inUnitClass < EEUnitClassCount() ? inPlayer->mUnitClassUpgrades[inUnitClass] : NULL;
}
#define EE_PLAYER_CLASS_SET(inCall) if (EEUnitStats* theStats = EEPlayerClassStats(this, inUnitClass)) theStats->inCall
// the class media loads: the player's upgrade of the unit class, if it has one (the class setters EEEvent called are
// ee_sim scenario event_native.rs')
void EEPlayer::LoadUnitClassButtons(long inUnitClass) { EE_PLAYER_CLASS_SET(Media(EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS, 0, this, NULL)); }
void EEPlayer::SetUnitClassMedia(long inUnitClass, long inMediaFlags) { EE_PLAYER_CLASS_SET(Media(EE_UNITS_UPGRADE_MEDIA_LOAD, inMediaFlags, this, NULL)); }
void EEPlayer::UnloadUnitClassButtons(long inUnitClass) { EE_PLAYER_CLASS_SET(Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS, 0, this, NULL)); }
void EEPlayer::UnloadUnitClassMedia(long inUnitClass) { EE_PLAYER_CLASS_SET(Media(EE_UNITS_UPGRADE_MEDIA_UNLOAD, 0, this, NULL)); }

// Returns true when the player has explored the tile (visibility above 1) or sees the whole map
bool EETile::IsSeenBy(EEPlayer* inPlayer)
{
    return this->GetVisibility(inPlayer->mPlayerID) > 1 || inPlayer->mSeesAll;
}

// Returns the owner's tech tree node of the technology that makes the unit's class
EETechTreeNode* EEUnit::GetTechTreeNode()
{
    return this->GetPlayer()->GetTechTree()->Get(this->GetUnitClass()->GetTechnology());
}

// out of line from ee/EEPlayer.h (its Rust function headers stay out of it)

long EEPlayerStatistics::Save(unsigned long, unsigned long, FSFile& outFile) { return ee_units_statistics_file(this, &outFile, true); }

static_assert(!std::is_polymorphic<EEPlayer>::value,
              "player/tech round 9: the players have no vtable (the kind is a record)");
static_assert(offsetof(EEPlayer, mKind) == 0, "ee_sim units player_kind.rs reads the kind at offset 0");

void EEPlayer::AddPendingUnits(bool inKeepID, bool inReleasePending) { ee_rts_eeplayer_add_pending_units(this, this->mGroupLists, inKeepID, inReleasePending); }
long EEPlayer::GetPopulationLimit(long inArg) { return (long)this->Dispatch(EE_UNITS_PLAYER_POPULATION_LIMIT, NULL, inArg, 0); }

int64_t EEPlayer::Dispatch(int32_t inOp, void* inObject, int64_t inA, int64_t inB, bool inBase) { return ee_units_player_virtual(EEPlayerRefs(this), inOp, inObject, inA, inB, inBase); }

RTSUnit* EEPlayer::GetUnit(unsigned long inUnitID) { return static_cast<RTSUnit*>(ee_rts_player_unit(this, inUnitID)); }

void EEPlayer::SetColor(const GEColor& inColor)
{
    ee_units_player_set_color(reinterpret_cast<float(*)[3]>(&this->mColor), reinterpret_cast<float(*)[3]>(&this->mShadeColor), reinterpret_cast<const float(*)[3]>(&inColor));
}
