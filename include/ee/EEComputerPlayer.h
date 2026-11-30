// C:\EEX\Empire Earth\AI Thread\EEComputerPlayer.h (RECONSTRUCTION; file name inferred). A
// computer player (RTTI EEComputerPlayer > EEPlayer > RTSPlayer; vtable 0x43a57c; sizeof 0xf58; EEComputerPlayer.cpp
// 0x2ce2e..0x412b1, key "EEComputerPlayer-Data"; ctors 0x2cf7e(2 args) and 0x2d03d, ??_G 0x2d021, dtor 0x2d0bb). Only
// what the decompiled units need: its own slots are not declared yet (the EEPlayer ones are inherited); fields by
// offset (provisional names). Requires ee/EEPlayer.h.
#ifndef EE_EECOMPUTERPLAYER_H
#define EE_EECOMPUTERPLAYER_H

#include "rust/sim/records.h"
#include "rust/sim/cp.h"             // EeCpFields (the plain members), the bodies over them
#include "ee/EEPlayer.h"

struct EEPUnitSwap;                         // (ee/EEPhysics.h)
struct EECPPlacement;                       // ee/EECPPlacement.h
class EEAIFOUnitsToKillScoringBase;         // ee/EEAIFOUnitsToKillScoringBase.h

// port (lane B of the AI Thread): the plain members (the tuning values, timers and flags Init sets and Load and Save
// read and write) are the Rust record EeCpFields (ee_sim::cp::fields), their bodies Rust's (cp::init, cp::save,
// cp::player); the placement, the engine and the engines' states the record EeCpObjects after it (ee_sim::cp::objects,
// player/tech round 6: Rust reads it at EeCpFields' offset plus its size, which EEWorldLayout.cpp checks)
class EEComputerPlayer : public EEPlayer, public EeCpFields, public EeCpObjects {
public:
    static const UString sData;             // 0x4e5c70 "EEComputerPlayer-Data" (chain 0x2ce2e; guard 0x4e5c68 bit 1) (provisional name)
    static const UString sCPUOnlyFlag;      // 0x4e5c58 "EEComputerPlayer-CPU Only Flag" (chain 0x2ce71; bit 2) (provisional name)
    // 0x2d03d (EEPPlayerHelper's CreatePlayer); both ctors: 0x2f1c8, the tuning members from the AI globals, the managers
    // (EeCpObjects: no placement, the next engine, kEECPEngineNext, no engine states until made). Player/tech round 9:
    // no vtable: the kind says computer before the Rust init (the original's vptr store), plain again before
    // EEPlayer's destructor; the overrides are ee_sim cp player_game.rs's, matched on the kind (units player_kind.rs)
    EEComputerPlayer() : EeCpObjects{NULL, 1, {}, NULL, NULL} { this->mKind = EeUnitsPlayerKindTag::Computer; ee_cp_pl_init((uint64_t)(uintptr_t)static_cast<EEPlayer*>(this)); }
    EEComputerPlayer(const UWideString& inName, unsigned long inPlayerID) : EEPlayer(inName, inPlayerID), EeCpObjects{NULL, 1, {}, NULL, NULL}
        { this->mKind = EeUnitsPlayerKindTag::Computer; ee_cp_pl_init((uint64_t)(uintptr_t)static_cast<EEPlayer*>(this)); }
    // the player as a computer player, or NULL (was dynamic_cast<EEComputerPlayer*>)
    static EEComputerPlayer* Of(EEPlayer* inPlayer) { return inPlayer != NULL && inPlayer->mKind == EeUnitsPlayerKindTag::Computer ? static_cast<EEComputerPlayer*>(inPlayer) : NULL; }
    // (??_G 0x2d021, dtor 0x2d0bb)
    ~EEComputerPlayer() { ee_cp_pl_destroy(((uint64_t)(uintptr_t)static_cast<EEPlayer*>(this))); this->mKind = EeUnitsPlayerKindTag::Plain; }
    // inline float getters: the AI compares load them onto the x87 stack (fld [mAidThreatThreshold]; fld st(1); fcompp) instead of
    // comparing against a memory operand (EECPMilitaryAidPackage 0x485892..0x485a2d) (provisional names)
    void SetCanAttack(bool inValue) { this->mCanAttack = inValue; }  // inline (EESMEffect::SetAIToggle 0x5c26da: 7 free sites set the budget)
    void SetIsCheating(bool inValue) { this->mIsCheating = inValue; }
    void SetCanBuild(bool inValue) { this->mCanBuild = inValue; }
    void SetCanExplore(bool inValue) { this->mCanExplore = inValue; }
    void SetCanGather(bool inValue) { this->mCanGather = inValue; }
    void SetCanDefend(bool inValue) { this->mCanDefend = inValue; }
    void SetIgnoreOthers(bool inValue) { this->mIgnoreOthers = inValue; }
    void SetFavoriteLandType(unsigned long inValue) { this->mFavoriteLandType = inValue; }  // inline (EESMEffect 0x5c2507)
    void SetFavoriteSeaType(unsigned long inValue) { this->mFavoriteSeaType = inValue; }
    void SetFavoriteAirType(unsigned long inValue) { this->mFavoriteAirType = inValue; }
    // 0x2e851 (ret 8): deletes inScorer.mCount own units by its scores (EECPDefenseCommander) (provisional name)

    // +0xb80 (0x68849 = its size(), 0x2ef5e = operator[]: EECPCivilizationManager 0x6fb5e/0x711ac)
    // port (the AI Thread cluster, round 2): the resource centres (+0xb80, EECPResourceCenter whole), the favourite
    // types' history (+0xba0), the units to kill (+0xbb0) and the danger zones are Rust lists (ee_sim::cp lists.rs),
    // the record's mLists (made by Init); the unused +0xb90 vector is gone
    // (+0xbc0: the combat manager, empty since stage 6 and deleted in the AI Thread cluster's round 2)
    // stage 6 (docs/AI_LUA_VERBS.md): the original civilization manager (+0xbc4) and its unit, build, resource,
    // research and wall managers are gone (the Lua verbs, data/ai/lib/verbs.lua); what the engine and the helper
    // queries still need: the placement searches (with the town centre tile), EeCpObjects::mPlacement
    // (+0xbc8..+0xbd0: the diplomacy, exploration and player interaction managers, deleted in stage 5)
    // port: the engine (EeCpObjects::mEngine, ee/EECPEngine.h), the next engine's state (mNextState, ee/EECPNext.h)
    // and the per-unit Lua interface's state (mUnitsState, ee_ai units_state.rs) are EeCpObjects' too
};

// port: true while EEWorld::CreatePlayers repairs a loaded game's players (EEComputerPlayer::RestoreManagers)
extern bool gDeferComputerPlayerRestore;

#endif
