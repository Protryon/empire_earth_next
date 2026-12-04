// C:\EEX\Empire Earth\Scenario Editor\EEUIFSEBrushGroup.h (RECONSTRUCTION; class and header names inferred). The
#ifndef EE_EEUIFSEBRUSHGROUP_H
#define EE_EEUIFSEBRUSHGROUP_H
#include "rust/game/screens.h"
class EEUIFSEBrushGroup {
public:
    GERectangle mRectangle;                 // +0x00
    UIControl* mButtons[5];                 // +0x10 (the brush radio buttons: shells, ee_game shells.rs)
    UITextLabel* mTitle;                    // +0x24
    unsigned long mBrushSize;                        // +0x28 (EEUIFSERBBrush::Check)
    bool mIsHighlightShown;                 // +0x2c
    bool mIsCentered;                       // +0x2d, half-tile outline flag; overall size remains0x30
};
#endif
