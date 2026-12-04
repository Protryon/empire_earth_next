// EEScenarioManager.h: EEScenarioManager and EECameraKey (backed by Rust ee_sim::scenario).
#ifndef EE_EESCENARIOMANAGER_H
#define EE_EESCENARIOMANAGER_H
#include "rust/sim/records.h"

class EECameraKey {
public:
    GETransformation mT00, mT40;
    GE3DPoint mOffset, mFocus;
    float mWait, mRate;
    bool mChanged;
};

class EEScenarioManager : public EeScenarioManagerFields {
public:
    EEScenarioManager() = delete;
    EECameraKey mK008;
    EeScenarioManagerData mData = {};
    EeScenarioMessages mMessages = {};
    EESMMediaStrings mMediaStrings;
};
#endif
