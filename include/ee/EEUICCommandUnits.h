// C:\EEX\Empire Earth\User Interface Thread\EEUICCommandUnits.h (RECONSTRUCTION; file name inferred). The main game
// form's right-drag command control: a right drag on the map turns a flat arrow model ("Unit Direction Model",
// "textures\Unit Facing Arrow") to the facing the selected units take; the release hands target and facing to the
// form's command mouse click action (RTTI EEUICCommandUnits > UIControl; vtable 0x449e8c, 35 slots: UIControl's 34 +
// StartCommand; the scenario editor's EESEUICCommandUnits derives from it; EEUICCommandUnits.cpp 0x257881..0x258464).
// Whole in Rust (ee_screens command_units.rs, round 29): the press, the map point, the facing and their snapshot are
// the record EeScreensCommandUnitsFields (the editor's subclass reads mFacing, mCanFace, mHasFacing); the action, the
// model and the texture stay C++. Requires lle/UIControl.h, ee/EEAction.h, ee/EEAMouseClick.h.
#ifndef EE_EEUICCOMMANDUNITS_H
#define EE_EEUICCOMMANDUNITS_H

#include "ee/EEUIRustControl.h"
#include "rust/game/records.h"

class EEAMouseClick;
class EESEARust;

class EEUICCommandUnits : public EEUIRustControl, protected EeScreensCommandUnitsFields, public EeScreensCommandUnitsObjects {
public:
    // 0x257881 (the user-defined control factory 0x274931; EESEUICCommandUnits 0x197274): a 2x2 rectangle at
    // gViewport's view rectangle top-left; references inListener
    // (inEditor: the scenario editor's, the original's EESEUICCommandUnits: a drag rotates the selected units through
    // its rotation action, a right click without a drag deletes the unit under the mouse; its ops are HostOp's)
    EEUICCommandUnits(UIForm* inForm, unsigned long inId, unsigned long inIndex, EEAMouseClick* inListener,
                      bool inEditor = false);
    // Destroys the command control, its arrow model and texture (and the editor's rotation action)
    virtual ~EEUICCommandUnits();
    // +0x88 0x25829c: a right button press at inLocation (EEUIFMainGame; the editor's 0x197383)
    void StartCommand(const GE2DPoint& inLocation) { this->Rust(EE_SCREENS_CU_DO_START, &inLocation); }
    // ComputeAngle, CopyData, DrawPolygons, the drag, the release (EEUIRustControl's overrides by the kind) and
    // StartCommand: ee_screens command_units.rs (EE_SCREENS_CU_DO_*) over the arrow's, the view's, the selection's
    // and the action's ops below
    long Rust(uint32_t inWhich, const GE2DPoint* inLocation = NULL)
    {
        return (long)ee_screens_command_units(this, this->Host(), inWhich, inLocation ? inLocation->GetX() : 0.0f, inLocation ? inLocation->GetY() : 0.0f);
    }
    EESEARust* mRotateAction = NULL;        // the editor's: new in the ctor, dereferenced by the dtor

};

#endif
