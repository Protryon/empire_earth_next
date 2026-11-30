// C:\EEX\Empire Earth\User Interface Thread\EEUICPortrait.h (RECONSTRUCTION; file name inferred). The main game
// form's selected-unit portrait: the unit's button cell, a level text and three bars (green and yellow progress, red
// background) (RTTI EEUICPortrait > UIControl; vtable 0x449fac, 34 slots). EEUICPortrait.cpp is
// 0x25861c..0x25952f (ctor, ??_G, dtor, then the members in alphabetical order, with EEPlayer's two inline lookups
// emitted after their first users). The `return 0` slots are ICF-folded (0xfca98, 0x1ad67e). Names are provisional.
// Requires lle/UIControl.h.
#ifndef EE_EEUICPORTRAIT_H
#define EE_EEUICPORTRAIT_H

#include "ee/EEUnitHandle.h"
#include "ee/EEUIRustControl.h"
#include "rust/game/records.h"

class EEUnit;

class EEUICPortrait : public EEUIRustControl, public EeScreensPortraitFields {
public:
    // 0x25861c (the user-defined control factory 0x274965; the scenario editor 0x1a4f39)
    EEUICPortrait(UIForm* inForm, const GERectangle& inRectangle, unsigned long inId, unsigned long inIndex,
                  bool inShowLevel)
        : EEUIRustControl(inId, inRectangle, inForm, inIndex, 0, EE_SCREENS_RC_PORTRAIT), EeScreensPortraitFields()
    {
        ee_screens_portrait_init(this, inRectangle.GetLeft(), inRectangle.GetTop(), inRectangle.GetRight(),
                                 inRectangle.GetBottom(), inShowLevel);
    }
    // Destroys the portrait, releasing its unit and button
    virtual ~EEUICPortrait() { ee_screens_portrait_free(this); }
    // The bars' rectangles, the drawing (+0x18 0x258987), the level text (+0x1c), the tooltip (+0x20), the click (+0x34,
    // and the right press +0x44), the help text while the mouse moves (+0x40) and the update from the unit:
    // ee_screens portrait.rs, by the kind (EEUIRustControl's overrides)

    // (+0x0a8 mFirstBar, +0x0ac mBackground, +0x0b0 mSecondBar: the bars are Rust's, ee_screens hud_draw.rs)
    // (+0x0b4 the unit, referenced: the record's mUnitID, its handle's id since R5a.4, read on the UI thread and in
    // CopyData; resolved by EEUnitHandleResolved)
};

#endif
