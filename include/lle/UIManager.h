#ifndef LLE_UIMANAGER_H
#define LLE_UIMANAGER_H
#include <stdint.h>
#include "lle/UIForm.h"
#include "rust/ui/managerobj.h"
#include "rust/ui/lle_manager.h"
#include "rust/game/records.h"
class LLE_API UIManager : public EeScreensUiManagerFields {
public:
    UIManager(GERasterizer* inRasterizer, unsigned long inNumberOfSurfaces, unsigned long inScreen, const UString& inUnused);
    ~UIManager();
    UIForm* GetCurrentForm() const { return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::CurrentForm)); }
    UIForm* GetFormByID(unsigned long id) const { return reinterpret_cast<UIForm*>(this->Call(EeUiManagerCall::FormById, (intptr_t)id)); }
    GERasterizer* GetRasterizer() const { return reinterpret_cast<GERasterizer*>(this->Call(EeUiManagerCall::Rasterizer)); }
    unsigned long GetScreen() const { return (unsigned long)this->Call(EeUiManagerCall::Screen); }
    void LockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 0); }
    long Pop() { return (long)this->Call(EeUiManagerCall::Pop); }
    long Push(UIForm* f) { return (long)this->Call(EeUiManagerCall::Push, (intptr_t)f); }
    void UnlockUIForCopyData() { this->Call(EeUiManagerCall::LockForCopy, 1); }
    void DisplayMessage(const UWideString& m, unsigned long a, UIForm* f, void (*cb)(UIForm*), bool fl);
    void DisplayPasswordPrompt(const UWideString& m, unsigned long a, void (*cb)(const char*), bool fl);
    class EEUIFScenarioEditor* GetScenarioEditorForm() const { return (class EEUIFScenarioEditor*)this->mScenarioEditorForm; }
    class EEUIFMainGame* GetMainGameForm() const { return (class EEUIFMainGame*)this->mMainGameForm; }
    intptr_t Call(EeUiManagerCall c, intptr_t a = 0, intptr_t b = 0, intptr_t cc = 0, float* f = NULL) const { return ee_ui_manager_call(this->mRust, c, a, b, cc, f); }
    URust<EeUiManager> mRust;
};
#endif
