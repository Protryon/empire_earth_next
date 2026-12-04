// C:\EEX\Low-Level Engine\User Interface\UIManager.h (RECONSTRUCTION). The UI root: the forms and the form stack,
#ifndef LLE_UIMANAGER_H
#define LLE_UIMANAGER_H
#include <stdint.h>
#include "lle/UIEvent.h"
#include "lle/UIForm.h"
#include "rust/ui/managerobj.h"
#include "rust/game/records.h"   // EeScreensUiManagerFields
class LLE_API UIManager : public EeScreensUiManagerFields {   // (the game's members: ee_screens ui_objects.rs)
public:
    UIManager(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen, const UString& inUnused);
    ~UIManager();
    void AddDirtyRectangle(const GERectangle& inRectangle, UIForm* inForm) { this->CallRect(EeUiManagerCall::AddDirtyRectangle, (intptr_t)inForm, inRectangle); }
    UIForm* GetCurrentForm() const { return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::CurrentForm)); }
    UIForm* GetFormByID(unsigned long inID) const { return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::FormById, (intptr_t)inID)); }
    GERasterizer* GetRasterizer() const { return reinterpret_cast<GERasterizer*>(this->Call(EeUiManagerCall::Rasterizer)); }
    unsigned long GetScreen() const { return (unsigned long)this->Call(EeUiManagerCall::Screen); }
    void LockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 0); }
    long Pop() { return (long)this->Call(EeUiManagerCall::Pop); }
    long Push(UIForm* inForm) { return (long)this->Call(EeUiManagerCall::Push, (intptr_t)inForm); }
    void SetMusicVolume(float inVolume) { this->CallPoint(EeUiManagerCall::SetMusicVolume, inVolume, 0.0f); }
    void StartMusic(const UWideString& inFileName) { this->Call(EeUiManagerCall::StartMusic, (intptr_t)(const char*)inFileName); }
    void UnlockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 1); }
    void DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inCallback)(UIForm*),
                        bool inFlag);
    void DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment,
                               void (*inCallback)(const char*), bool inFlag);
    void DisplayQuestion(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, void (*inYes)(UIForm*),
                         void (*inNo)(UIForm*));
    class EEUIFScenarioEditor* GetScenarioEditorForm() const { return (class EEUIFScenarioEditor*)this->mScenarioEditorForm; }
    class EEUIFMainGame* GetMainGameForm() const { return (class EEUIFMainGame*)this->mMainGameForm; }
    intptr_t Call(EeUiManagerCall inCall, intptr_t inA = 0, intptr_t inB = 0, intptr_t inC = 0, float* ioF = NULL) const { return ee_ui_manager_call(this->mRust, inCall, inA, inB, inC, ioF); }
    intptr_t CallRect(EeUiManagerCall inCall, intptr_t inA, const GERectangle& inRectangle) const { return this->Call(inCall, inA, 0, 0, UIF4(inRectangle)); }
    intptr_t CallPoint(EeUiManagerCall inCall, float inX, float inY) const { return this->Call(inCall, 0, 0, 0, UIF4(inX, inY)); }
    URust<EeUiManager> mRust;                     // the state (managerobj.rs)
};
#endif
