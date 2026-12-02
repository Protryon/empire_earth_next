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

// ---- the tech tree's C++ calls for Rust (were EETechTree.cpp's; ee_game tech_tree host.rs, load.rs)
#include "ee/EEEvent.h"

static_assert(kTechEpochPrehistoric == 0 && kTechNone == 100000 && kTechFirstNodeID == 1000 &&
              IDS_PREHISTORIC_AGE == 30145, "ee_game tech_tree load.rs");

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

#define TK_P64(x) ((int64_t)(intptr_t)(x))
#define TK_VARIANT EEGameVariant::GetGameVariant(gWorld.mGameOptions.mVariant)
#define TK_PL ((EEPlayer*)p)

// the cost factors (host.rs; EEPWorldHelper.cpp's default)
double EECore10OpAF(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);   // EEGraphics.cpp
double EECore9OpD7F(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::TkStatsCostScale: return ((EEUnitStats*)p)->mCostScale;
    default: return EECore10OpAF(inOp, p, a, f);
    }
}

// the tech tree's C++ calls and members (gamecpp tech.rs; p the node, the epoch, the tree or the player; EEServer.cpp's
// EECore11OpC6 default): one statement each
int64_t EECore11OpC7(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    case O::TbButtonGet: return TK_P64(EEButtonObject::Get((unsigned long)a[0]));
    case O::TkVariant: return TK_P64(static_cast<EeDataGameVariantFields*>(TK_VARIANT));
    case O::TkInCostSet: return gUnitSetManager.GetSet(TK_VARIANT->mCostSet) != NULL && gUnitSetManager.GetSet(TK_VARIANT->mCostSet)->Contains((long)a[0]);
    case O::TkClassHasRallyPoint: return gUnitClassTable[a[0]] != NULL && gUnitClassTable[a[0]]->HasRallyPoint();
    case O::TkPushId: ((std::vector<long>*)a[0])->push_back((long)a[1]);
        break;
    case O::TkPostShowEpochName: gUserInterface->PostShowEpochName();
        break;
    case O::TkMainGameForm: return TK_P64(gUIManager->GetMainGameForm());
    case O::TkRefreshGroup: gUIManager->GetMainGameForm()->mRefreshGroup = true;
        break;
    case O::TkEventsEnabled: gEventsEnabled = a[0] != 0;
        break;
    case O::TkAssert: ESVERIFY_AT(false, a[0]);
        break;
    case O::TkEvent: return TK_P64(EEEvent::Get((long)a[0]));
    case O::TkEventEffects: return (int64_t)((EEEvent*)p)->GetNumEffects();
    case O::TkEventEffect: return TK_P64((EEEventEffect*)ee_scenario_ev_effect_at((unsigned long)(((EEEvent*)p)->GetEffect((long)a[0]))));
    case O::TkFilePosition: return ((FSFileSpec*)p)->GetPosition(*(long*)a[0]);
    default: ESVERIFY_AT(inOp == EeGameCpp::UnGetComplex, 1);   // the end of the chain
    }
    return 0;
}

// out of line from ee/EEPlayer.h (its Rust function headers stay out of it)

EEActiveGroup* EEActiveGroup::New(EEPlayer* inPlayer) { return static_cast<EEActiveGroup*>(static_cast<EEGroup*>(ee_units_group_new(2, inPlayer, 0))); }


long EEPlayerStatistics::Save(unsigned long, unsigned long, FSFile& outFile) { return ee_units_statistics_file(this, &outFile, true); }

static_assert(!std::is_polymorphic<EEPlayer>::value,
              "player/tech round 9: the players have no vtable (the kind is a record)");
static_assert(offsetof(EEPlayer, mKind) == 0, "ee_sim units player_kind.rs reads the kind at offset 0");

void EEPlayer::AddPendingUnits(bool inKeepID, bool inReleasePending) { ee_rts_eeplayer_add_pending_units(this, this->mGroupLists, inKeepID, inReleasePending); }
void EEPlayer::RefundTechnology(EETechnology* inTechnology, long inUnitType, float inFraction) { ee_units_player_econ(EEPlayerRefs(this), EE_UNITS_ECON_REFUND_TECHNOLOGY, inTechnology, inUnitType, 0, 0, 0, 0, inFraction, NULL); }
long EEPlayer::ScaleCost(long inCost) { return (long)this->Dispatch(EE_UNITS_PLAYER_SCALE_COST, NULL, inCost, 0); }
long EEPlayer::GetPopulationLimit(long inArg) { return (long)this->Dispatch(EE_UNITS_PLAYER_POPULATION_LIMIT, NULL, inArg, 0); }

int64_t EEPlayer::Dispatch(int32_t inOp, void* inObject, int64_t inA, int64_t inB, bool inBase) { return ee_units_player_virtual(EEPlayerRefs(this), inOp, inObject, inA, inB, inBase); }

RTSUnit* EEPlayer::GetUnit(unsigned long inUnitID) { return static_cast<RTSUnit*>(ee_rts_player_unit(this, inUnitID)); }

void EEPlayer::SetColor(const GEColor& inColor)
{
    ee_units_player_set_color(reinterpret_cast<float(*)[3]>(&this->mColor), reinterpret_cast<float(*)[3]>(&this->mShadeColor), reinterpret_cast<const float(*)[3]>(&inColor));
}


// out of line from ee/EEPlayer.h: the tech tree classes' bodies (were EETechTree.cpp's; its Rust function headers stay
// out of the class header)

EETechTree::EETechTree() { ee_gamecpp_tech_tree_init(this); }
EETechTree::~EETechTree() { ee_gamecpp_tech_tree_free(this); }
EETechTreeNode* EETechTree::Get(long inID) { return (EETechTreeNode*)ee_gamecpp_tech_obj_get(this, inID); }
EEPlayer* EETechTree::GetPlayer() { return (EEPlayer*)ee_gamecpp_tech_tree_player(this); }

int32_t EETechHost(void* inTree, int32_t inOp, EeTechHostIo* io) { return ee_gamecpp_tech_host(inTree, inOp, io); }
