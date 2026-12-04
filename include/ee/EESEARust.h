// The scenario editor's actions whole in Rust (ee_screens editor_whole.rs; port addition, no original address): the
// kinds of EESEARust (ee/EEARust.h: one EEARust kind whose record holds the Rust action): the save, test, exit and
// quick save actions, the tech lists' move, the rotation, the trigger area's rectangle, the blank and random maps,
// the wall and gate placements (the original's EESEASaveScenario, EESEATestScenario, EESEAExitScenario,
// EESEAQuickSaveScenario, EESEATechTree, EESEARotateUnits, EESEAPaintArea, EESEACreateBlankMap, EESEACreateRandomMap,
// EESEAPlaceWall, EESEAPlaceGate, EESEAPlaceUnit, EESEAMoveUnit, EESEADeleteUnit). Requires what ee/EEARust.h does.
#ifndef EE_EESEARUST_H
#define EE_EESEARUST_H

#include <stdint.h>

#include "ee/EEARust.h"
#include "lle/UIEvent.h"

class UIForm;

// The editor hosts' operands (this lane's statement hosts: p their handles, f their floats): the made object's out
// slot p0, the form p1, the rectangle f0..f3 (left, top, right, bottom: Rust computes a GERectangle(point, width,
// height)'s right and bottom as its constructor does), the shell arguments at p (int64_t: their count, then them)
inline void*& EESEOutSlot(void* const* p) { return *static_cast<void**>(p[0]); }
inline UIForm* EESEForm(void* const* p) { return static_cast<UIForm*>(p[1]); }
inline GERectangle EESERect(const float* f) { return GERectangle(f[0], f[1], f[2], f[3]); }

// The editor's events whole in Rust (ee_screens editor_events.rs): the hide-UI box, the viewport change, the
// toolbar's quick load and quick save, the trigger screens' slider label, check box display and area/object refill
// and the effect editors' own events (the original's EESEEHideUI, EESEEChangeViewport, EESEEQuickLoad,
// EESEEQuickSave, EESEESliderChange, EESEECheckDisplay, EESEEUseObjectArea, EESETSETCAMGModifyObject,
// EESETSETMSDCameraScrollChange, EESETSETSAAAttributeChange, EESEEUseAreaObject, EESEEMoveAreaObject,
// EESEEFaceAreaObject), and the editor tabs' (EEUIFSEEMapType, EEUIFSEESortUnitList, EESEEChangeStartEpoch,
// EESEEGameUnitLimit). Requires lle/UIEvent.h for EESEERust.

// An editor event (once the class EESEERust, LLE/UI round 11: the UIEvent kind ScenarioEditor, ee_ui eventobj.rs):
// its Rust event, made by Rust with its members or by its kind and object
inline UIEvent* EESEENew(EeScreensSeeEvent* inEvent) { return new UIEvent(EeUiEventKind::ScenarioEditor, (uintptr_t)inEvent); }

// EESEEGameUnitLimit(label, modifier, offset): the unit limit per player into the game page's label 0x162, then
// UIESliderChange's "%g" of the slider's value * modifier + offset into the label (no value maps to a string)
inline UIEvent* EESEENewUnitLimit(void* inLabel, float inModifier, long inOffset)
{
    return EESEENew(ee_screens_see_new_slider(EE_SCREENS_SEE_UNIT_LIMIT, inLabel, "%g", inModifier, (float)inOffset));
}

#endif
