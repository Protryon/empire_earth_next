// C:\EEX\Empire Earth\User Interface Thread\EEUIManager.h (RECONSTRUCTION; file name inferred). The game's UI
#ifndef EE_EEUIMANAGER_H
#define EE_EEUIMANAGER_H
#include "rust/game/records.h"
#include "rust/game/screens.h"   // EeScreensUiManagerFields (ee_screens ui_objects.rs)
#include "ee/EEGameUI.h"
#include "lle/UIManager.h"
typedef void (*EEUIFErrorCallback)(UIForm* inForm);
typedef void (*EEUIFPasswordCallback)(const char* inPassword);
struct EEUIFErrorCallbackData {
    EEUIFErrorCallback mCallback;           // +0x00
    void* mData;                            // +0x04
};
inline void EEUIFErrorDisplay(UIManager* inManager, unsigned long inKind, const UWideString& inMessage,
                              unsigned long inAlignment, void* inData, EEUIFErrorCallback inFirst,
                              EEUIFErrorCallback inSecond, UIForm* inCloseForm, bool inFlag)
{
    gEEGameUI.mErrorDisplay(inManager, inKind, inMessage, inAlignment, inData, inFirst, inSecond, inCloseForm, inFlag);
}
typedef UIManager EEUIManager;
inline void UIManager::DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                      EEUIFErrorCallback inCallback, bool inFlag)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_MESSAGE, inMessage, inAlignment, inForm, inCallback, NULL, NULL, inFlag);
}
inline void UIManager::DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment,
                                             EEUIFPasswordCallback inCallback, bool inFlag)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_PASSWORD, inMessage, inAlignment, NULL, (EEUIFErrorCallback)inCallback, NULL,
                      NULL, inFlag);
}
inline void UIManager::DisplayQuestion(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm,
                                       EEUIFErrorCallback inYes, EEUIFErrorCallback inNo)
{
    EEUIFErrorDisplay(this, EE_SCREENS_DIALOG_QUESTION, inMessage, inAlignment, inForm, inYes, inNo, NULL, false);
}
extern EEUIManager* gUIManager;
#endif
