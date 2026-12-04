#ifndef EE_EEUIFSCENARIOEDITOR_H
#define EE_EEUIFSCENARIOEDITOR_H
#include "ee/EEUnitHandle.h"
#include "rust/game/screens.h"
#include "lle/UIForm.h"
#include "ee/EECivilization.h"
class EESELoadThread; class EEUnit;
extern GEViewport gViewport;
void EEPreviewPlacement(const GE2DPoint& inLocation);
extern bool gB4C3220;
class EEUIFScenarioEditor : public UIForm {
public:
    EEUIFScenarioEditor(UIManager* inManager) : UIForm(1000, 0xf, inManager, -1, true)
        { ee_screens_sefm_construct(this, &this->mRust); ee_ui_form_set_kind(this->UIForm::mRust, EeUiFormKind::ScenarioEditor); }
    int32_t Call(uint32_t inWhat, int32_t inA = 0, void* inP = NULL, const float* inR = NULL) const { return ee_screens_sefm_call(this->mRust, inWhat, inA, inP, inR); }
    void ResumeCurrentGroup() { this->Call(EE_SCREENS_SEFM_RESUME_GROUP); }
    void ClearSelection() { this->Call(EE_SCREENS_SEFM_CLEAR_SELECTION); }
    void SetLoadText(const UWideString& inText) { this->Call(EE_SCREENS_SEFM_SET_LOAD_TEXT, inText.GetLength() > 0 ? 1 : 0, const_cast<UWideString*>(&inText)); }
    EEUnit* GetSelectedUnit(unsigned long inIndex) const { EEUnit* u; EEUnitHandleResolve(ee_screens_sefm_selected(this->mRust, (ptrdiff_t)inIndex), u); return u; }
    uint32_t TriggerSubOp(long inScreen, uint32_t inWhat, uint32_t inA = 0, uint32_t inB = 0) const
        { return ee_screens_sets_sub_op((EeScreensSeTriggerTab*)ee_screens_segr_tab((EeScreensSeGroup*)ee_screens_sefm_get(this->mRust, EE_SCREENS_SEFM_GROUP + EE_SCREENS_SE_EDITOR_TAB_TRIGGERS)), (uint32_t)inScreen, inWhat, inA, inB); }
    void UnitCall(uint32_t inWhat, int32_t inA = 0, void* inP = NULL) const
        { ee_screens_seun_call((EeScreensSeUnit*)ee_screens_segr_tab((EeScreensSeGroup*)ee_screens_sefm_get(this->mRust, EE_SCREENS_SEFM_GROUP + EE_SCREENS_SE_EDITOR_TAB_UNITS)), inWhat, inA, 0.0f, 0.0f, inP); }
    EESELoadThread* GetLoadThread() const { return (EESELoadThread*)ee_screens_sefm_get(this->mRust, EE_SCREENS_SEFM_LOAD_THREAD); }
    EECivilization mC1A0;
    EeScreensSeForm* mRust;
};
#endif
