// EESEUnit.h
#ifndef EE_EESEUNIT_H
#define EE_EESEUNIT_H
#include "lle/GERhombus.h"
#include "ee/EETechTreeTechID.h"
#include "rust/game/screens.h"
#include "lle/GEColor.h"

typedef EeScreensBuildWallFields EEUIBuildWall;
typedef EeScreensBuildGateFields EEUIBuildGate;
void EEUIBuildWallUpdate(EEUIBuildWall* inWall, const GE2DPoint& inLocation);
void EEUIBuildGateUpdate(EEUIBuildGate* inGate, const GE2DPoint& inLocation);

class UIForm;

struct EESEUnit {
    explicit EESEUnit(UIForm* inForm) : mForm(inForm) { this->mRhombus.SetColor(GEColor(0.0f, 0.0f, 0.0f)); }
    GERhombus mRhombus;                     // +0x04
    EEUIBuildWall mBuildWall = ee_screens_wall_new(true);   // +0x1c (the original's EESEUIBuildWall)
    EEUIBuildGate mBuildGate = ee_screens_gate_new(true);   // +0x3c (EESEUIBuildGate)
    GERectangle mPanelRectangle;            // +0x5c
    UIForm* mForm;
};
#endif
