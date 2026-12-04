// C:\EEX\Empire Earth\Scenario Manager\EEScenarioManager.h (RECONSTRUCTION; file name inferred). The scenario
// manager the world owns (gWorld.mScenarioManager, +0xb24; new 0x23c bytes, ctor 0x1afa90 at 0x1a5940). Only
// what decompiled units call so far; provisional names. Layout not decoded yet: no
// members declared. Layout
// below. Requires <vector>, lle/UWideString.h, ee/EECameraKey.h, ee/EEAreaUtilities.h.
#ifndef EE_EESCENARIOMANAGER_H
#define EE_EESCENARIOMANAGER_H

#include "lle/FSFile.h"
#include "rust/sim/records.h"
#include "rust/sim/scenario.h"

class EECameraKey {
public:
    EECameraKey() {  }

    GETransformation mT00;                  // +0x00
    GETransformation mT40;                  // +0x40
    GE3DPoint mOffset;                      // +0x80
    GE3DPoint mFocus;                       // +0x8c
    float mWait;                            // +0x98
    float mRate;                            // +0x9c (1 / duration)
    bool mChanged;                          // +0xa0
};



// TEST ONLY (EE-SIM --scenario): the driver ends each shown dialog message at the next communications tick (as a
// player who reads every one through), and the UI's end of a message (EEPhysics' message 0x508) is ignored: the
// scenario's dialogs, and the cinematics that wait for them, then follow the game's ticks, not the wall clock
extern bool gScenarioSimDialogs;

// The numbers (+0x200..+0x238: the clocks, id counters, cinematic and dialog flags) and the timed effects (+0x164)
// are the Rust record EeScenarioManagerFields (ee_scenario manager.rs), with the members' names and C++ types
// No vtable (scenario/RTS round 4): the original's FSPersistent base (vtable 0x445fd8) and its own slots were only
// ever called through EEScenarioManager* (EEPTPRestorable<EEScenarioManager>, the world, the physics), so they are
// plain members; the original's sizeof 0x23c
class EEScenarioManager : public EeScenarioManagerFields {
public:
    EEScenarioManager();
    // were FSPersistent's slots (vtable 0x445fd8; EEPTPRestorable<EEScenarioManager> calls them by type)
    // Resets, then reads triggers, conditions, effects, objects, areas, timed and pending effects (dropped when loading
    // a scenario), ID counters, clocks, media strings, start camera and dialog messages; returns the first error
    // (after Reset, ee_scenario manager.rs load over the stream, the elements created and kept here: EEScenarioHost.cpp's
    // stream callback; entry.rs adds the simulation capture's SMSV record)
    // +0x04 0x1b404a
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_scenario_en_manager_load(this, &inFile, inMajorVersion, inMinorVersion); }
    // Writes triggers, conditions, effects, objects and areas (not the built-ins), timed and pending effects, ID
    // counters, clocks, media strings, start camera and dialog messages; returns the first write error (ee_scenario
    // manager.rs save over the stream)
    // +0x0c 0x1b4d1a
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_scenario_en_manager_save(this, &outFile, inMajorVersion, inMinorVersion); }
    // Destroys the scenario: unloads the unit class media Prepare loaded and deletes every trigger, condition, effect,
    // object, area and pending effect
    // +0x10 (??_G 0x1afb95)
    ~EEScenarioManager() { ee_scenario_en_round(this, EE_SCENARIO_MN_DESTROY, NULL, 0, 0); ee_scenario_lists_free(this->mLists); ee_scenario_messages_free(&this->mMessages); ee_scenario_manager_data_free(&this->mData); }

    // EEScenarioManager.cpp's own members (provisional names unless stated)
    // Empties the scenario back to its defaults (an Always True condition, a Do Nothing effect, a None object, the
    // Off Map and Previous Location areas); zeroes the clocks and ID counters, clears the timed and pending effects
    // (ee_scenario entry.rs: the numbers and the timed effects, manager.rs reset; the lists and their built-ins, lists.rs
    // reset)
    // 0x1afbb1 (the ctor and Load 0x1b4081)
    void Reset() { ee_scenario_en_manager(this, EE_SCENARIO_MN_RESET); }
    EESMArea* GetArea(unsigned long inIndex) { return (EESMArea*)this->GetEntry(EE_SCENARIO_LIST_AREAS, inIndex); }
    EESMObject* GetScenarioObject(unsigned long inIndex) { return (EESMObject*)this->GetEntry(EE_SCENARIO_LIST_OBJECTS, inIndex); }
    void* GetEntry(unsigned long inList, unsigned long inIndex) const { return ee_scenario_lists_at(this->mLists, inList, inIndex); }
    // Layout: the ctor 0x1afa90 (member ctors in order) and the Save/Load field census of
    // Vector element types are unproven unless stated (4-byte elements: `_Buy` ICF-folded with vector<long>'s);
    // member names by offset.
    EECameraKey mK008;                      // +0x008 (ctor 0x12883b)
    // the export file name (+0x0ac), the last chat text (+0x0c0), the unit classes whose media Prepare loaded
    // (+0x0d4) and the trigger text import's errors (+0x154): a Rust record (ee_scenario elements.rs)
    EeScenarioManagerData mData = {};
    EeScenarioMessages mMessages = {};      // +0x144 (0x40-byte elements by value; a Rust array, ee_scenario elements.rs)
    EESMMediaStrings mMediaStrings;         // +0x174 (sizeof 0x8c)
    // +0x200..+0x238: EeScenarioManagerFields (mGameResult, mSavedZoom, mStartX, mStartY, mTime, mTriggerTimer,
    // mCinematicStartTime, mSavedCameraMode, mNext{Trigger,Condition,Effect,Object,Area}ID, mB234, mIsMovingCamera,
    // mShowDebugIDs, mIsShowingDialog, mIsEndingCinematic)
};

#endif
