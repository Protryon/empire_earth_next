// Rust-allocated main panel group (ee_game screens ui15a_direct.rs); Reset() view for EEUnitClass.cpp.
#ifndef EE_EEUIFMGMAINGROUP_H
#define EE_EEUIFMGMAINGROUP_H
#include "rust/game/records.h"
class EEUIFMGMainGroup : public EeScreensMainGroupFields {
public:
    void Reset() { this->mReset = true; }
};
#endif
