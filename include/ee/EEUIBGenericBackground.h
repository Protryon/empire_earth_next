// C:\EEX\Empire Earth\User Interface Thread\EEUIBGenericBackground.h (RECONSTRUCTION; file name inferred). A bitmap
// background drawn tinted and scaled (RTTI EEUIBGenericBackground > UIBitmapBackground; vtable 0x449c84).
// EEUIBGenericBackground.cpp is 0x254911..0x255c2a. Only what its users need is declared
// so far. Layout from the ctor 0x254a05 (sizeof 0x98: EEUIFError's `new`); member names are provisional. Requires
// lle/UIBitmapBackground.h.
#ifndef EE_EEUIBGENERICBACKGROUND_H
#define EE_EEUIBGENERICBACKGROUND_H
#include "rust/game/records.h"
#include "rust/game/screens.h"
#include "lle/UIBitmapBackground.h"

class EEUIBGenericBackground : public UIBitmapBackground, public EeScreensBackgroundFields {
public:
    // 0x254a05: UIBitmapBackground(inID, inTextureFileName, inDescription, GERectangle(), inLayout, inForm,
    // inDrawPriority, inVisible); then +0x7c, +0x94 and the colour (+0x88: GEColor(), then inColor), +0x80, +0x84
    EEUIBGenericBackground(unsigned long inBackgroundID, const UString& inTextureFileName,
                           const GETextureDescription& inDescription, const UILayoutUtility& inLayout,
                           UIForm* inForm, unsigned long inDrawPriority, const GEColor& inColor, bool inVisible,
                           float inOpacity, float inScaleX, float inScaleY, unsigned long inFlags)
        : UIBitmapBackground(inBackgroundID, inTextureFileName, inDescription, GERectangle(), inLayout, inForm,
                             inDrawPriority, inVisible),
          EeScreensBackgroundFields()
    {
        ee_screens_gb_construct((uintptr_t)this, inOpacity, (uint32_t)inFlags, (uintptr_t)&inColor, inScaleX, inScaleY);
        this->mKind = EeUiBgKind::Generic;
    }
    // DrawBackground (+0x14 0x255131: the tinted background inside the side insets, then the frame pieces mFrameFlags
    // asks for, clipped to the redraw rectangle; ee_screens frame.rs) and Open (+0x08 0x255675: the base's, then the
    // frame scaled to the game window against the form's designed size; backgrounds_calls.rs) are the kind's
    // (ee_screens list_kinds.rs bg_virt)
    void SetScale(float inScaleX, float inScaleY)
    {
        this->mScaleX = inScaleX;
        this->mScaleY = inScaleY;
    }

    // (+0x88 mColor, the tint: the record's, three floats as GEColor's)
};

#endif
