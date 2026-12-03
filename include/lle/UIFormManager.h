// C:\EEX\Low-Level Engine\User Interface\UIFormManager.h (RECONSTRUCTION). An application object a form owns
// (UIForm::SetFormManager deletes the previous one). Interface only: the vtable (0x10098b00) holds the scalar deleting
// dtor alone; the inline members (ctor 0x100594ef, dtor 0x100594f8, implicit copy ctor 0x100594ff, ??_E 0x1005950a)
// are emitted first by UIBackground.cpp. sizeof 4 (??_E stride).
// No vtable (game core round 24): the vtable pointer's slot holds the manager's kind; the form deletes its manager by
// the kind in Rust (ee_ui lle_chains.rs form_manager_delete, ee_game screens form_managers.rs). The managers are
// Rust-made (LLE/UI round 13) but the campaign selection's (ee/EECampaignFormManager.h; the game room's C++ class,
// ee/EEWonNetAvailableGameFormManager.h, is left for EEUserInterface.cpp's unused members only).
#ifndef LLE_UIFORMMANAGER_H
#define LLE_UIFORMMANAGER_H
#include <stdint.h>

enum UIFormManagerKind : uintptr_t { kUIFormManagerPostGame = 1, kUIFormManagerScenarioIntro, kUIFormManagerCampaign, kUIFormManagerWonGames };

class LLE_API UIFormManager {
public:
    uintptr_t mKind;   // a UIFormManagerKind (+0x00, the vtable pointer's slot)
protected:
    explicit UIFormManager(UIFormManagerKind inKind) : mKind(inKind) {}
    ~UIFormManager() {}   // a manager is deleted by its kind (form_managers.rs)
};

#endif
