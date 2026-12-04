// Rust-allocated left-drag selection control (ee_game screens ui_make.rs); TEST ONLY layout view for EETestFixture.cpp.
#ifndef EE_EEUICSELECTUNITS_H
#define EE_EEUICSELECTUNITS_H
#include "lle/UIControl.h"
#include "rust/game/records.h"
class EEUICSelectUnits : public UIControl, protected EeScreensSelectUnitsFields, public EeScreensSelectUnitsObjects {
public:
    bool GetIsDragging() const { return this->mDragging; }
    const GE2DPoint& GetDragEnd() const { return *reinterpret_cast<const GE2DPoint*>(&this->mDragEnd); }
};
#endif
