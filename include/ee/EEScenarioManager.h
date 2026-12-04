// EEScenarioManager.h: EEScenarioManager and EECameraKey (backed by Rust ee_sim::scenario).
#ifndef EE_EESCENARIOMANAGER_H
#define EE_EESCENARIOMANAGER_H

#include "lle/FSFile.h"
#include "rust/sim/records.h"
#include "rust/sim/scenario.h"

class EECameraKey {
public:
    EECameraKey() {}

    GETransformation mT00;                  // +0x00
    GETransformation mT40;                  // +0x40
    GE3DPoint mOffset;                      // +0x80
    GE3DPoint mFocus;                       // +0x8c
    float mWait;                            // +0x98
    float mRate;                            // +0x9c
    bool mChanged;                          // +0xa0
};

extern bool gScenarioSimDialogs;

class EEScenarioManager : public EeScenarioManagerFields {
public:
    EEScenarioManager() : EeScenarioManagerFields() { this->mTimedEffects = ee_scenario_timed_new(); this->mLists = ee_scenario_lists_new(); this->Reset(); }
    long Load(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& inFile) { return ee_scenario_en_manager_load(this, &inFile, inMajorVersion, inMinorVersion); }
    long Save(unsigned long inMajorVersion, unsigned long inMinorVersion, FSFile& outFile) { return ee_scenario_en_manager_save(this, &outFile, inMajorVersion, inMinorVersion); }
    ~EEScenarioManager() { ee_scenario_en_round(this, EE_SCENARIO_MN_DESTROY, NULL, 0, 0); ee_scenario_lists_free(this->mLists); ee_scenario_messages_free(&this->mMessages); ee_scenario_manager_data_free(&this->mData); }

    void Reset() { ee_scenario_en_manager(this, EE_SCENARIO_MN_RESET); }
    EESMArea* GetArea(unsigned long inIndex) { return (EESMArea*)this->GetEntry(EE_SCENARIO_LIST_AREAS, inIndex); }
    void* GetEntry(unsigned long inList, unsigned long inIndex) const { return ee_scenario_lists_at(this->mLists, inList, inIndex); }

    EECameraKey mK008;                      // +0x008
    EeScenarioManagerData mData = {};
    EeScenarioMessages mMessages = {};      // +0x144
    EESMMediaStrings mMediaStrings;         // +0x174
};

#endif
