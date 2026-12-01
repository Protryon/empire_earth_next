// C:\EEX\Low-Level Engine\User Interface\UIFormManager.h (RECONSTRUCTION). An application object a form owns
// (UIForm::SetFormManager deletes the previous one). Interface only: the vtable (0x10098b00) holds the scalar deleting
// dtor alone; the inline members (ctor 0x100594ef, dtor 0x100594f8, implicit copy ctor 0x100594ff, ??_E 0x1005950a)
// are emitted first by UIBackground.cpp. sizeof 4 (??_E stride).
// No vtable (game core round 24): the vtable pointer's slot holds the manager's kind, so the game's subclasses keep
// their members' offsets (EEUISCIFormManager's record EeScreensSciFormFields), and the form deletes its manager by
// the kind through the game's deleter (gUIFormManagerDelete, EEScreens.cpp's).
#ifndef LLE_UIFORMMANAGER_H
#define LLE_UIFORMMANAGER_H
#include <stdint.h>

enum UIFormManagerKind : uintptr_t { kUIFormManagerPostGame = 1, kUIFormManagerScenarioIntro, kUIFormManagerCampaign, kUIFormManagerWonGames };

class LLE_API UIFormManager {
public:
    uintptr_t mKind;   // a UIFormManagerKind (+0x00, the vtable pointer's slot)
protected:
    explicit UIFormManager(UIFormManagerKind inKind) : mKind(inKind) {}
    ~UIFormManager() {}   // a manager is deleted by its kind (gUIFormManagerDelete)
};

// the game's delete by kind (User Interface.cpp's storage; EEScreens.cpp sets it at static initialization)
extern void (*gUIFormManagerDelete)(UIFormManager* inManager);

#endif
