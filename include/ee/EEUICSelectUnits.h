// C:\EEX\Empire Earth\User Interface Thread\EEUICSelectUnits.h (RECONSTRUCTION; file name inferred). The main game
// form's left-drag selection control (RTTI EEUICSelectUnits > UIControl; vtable 0x44a038; EEUICSelectUnits.cpp
// 0x25952f..0x259f7f): a drag draws a box (eight lines: four black shadow lines, four white) and hands it to the
// lasso action, a click to the mouse click action. Whole in Rust (ee_screens select_units.rs, round 29): the box, the
// drag's points and flags are the record EeScreensSelectUnitsFields (the scenario editor's EESEUICTriggerSelectUnits
// reads it); the two actions stay C++ (the lines are drawn from Rust). Requires lle/UIControl.h, ee/EEAction.h, ee/EEAMouseClick.h,
// ee/EEALasso.h.
#ifndef EE_EEUICSELECTUNITS_H
#define EE_EEUICSELECTUNITS_H

#include "ee/EEUIRustControl.h"
#include "rust/game/records.h"

class EEAMouseClick;
class EEALasso;

class EEUICSelectUnits : public EEUIRustControl, protected EeScreensSelectUnitsFields, public EeScreensSelectUnitsObjects {
public:
    // 0x25958f (the user-defined control factory 0x2748f7; EESEUICTriggerSelectUnits 0x1973a8): a 2x2 rectangle at
    // gViewport's view rectangle top-left; references inClick and inLasso
    // (inTrigger: the scenario editor's trigger tab's, whose right button drives the left-button handlers with
    // mRightButton set: the original's EESEUICTriggerSelectUnits)
    EEUICSelectUnits(UIForm* inForm, unsigned long inId, unsigned long inIndex, EEAMouseClick* inClick,
                     EEALasso* inLasso, bool inTrigger = false);
    // New (port), TEST ONLY readers for the UI fixture's box selection (EETestFixture.cpp)
    bool GetIsDragging() const { return this->mDragging; }
    const GE2DPoint& GetDragEnd() const { return *reinterpret_cast<const GE2DPoint*>(&this->mDragEnd); }
};

#endif
