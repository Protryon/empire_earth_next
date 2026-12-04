#ifndef EE_EEUIMANAGER_H
#define EE_EEUIMANAGER_H
#include "rust/game/records.h"
#include "rust/game/screens.h"
#include "ee/EEGameUI.h"
#include "lle/UIManager.h"
typedef void (*EEUIFErrorCallback)(UIForm* inForm);
typedef void (*EEUIFPasswordCallback)(const char* inPassword);
struct EEUIFErrorCallbackData { EEUIFErrorCallback mCallback; void* mData; };
typedef UIManager EEUIManager;
inline void UIManager::DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, EEUIFErrorCallback inCallback, bool inFlag)
    { gEEGameUI.mErrorDisplay(this, EE_SCREENS_DIALOG_MESSAGE, inMessage, inAlignment, inForm, inCallback, NULL, NULL, inFlag); }
inline void UIManager::DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment, EEUIFPasswordCallback inCallback, bool inFlag)
    { gEEGameUI.mErrorDisplay(this, EE_SCREENS_DIALOG_PASSWORD, inMessage, inAlignment, NULL, (EEUIFErrorCallback)inCallback, NULL, NULL, inFlag); }
extern EEUIManager* gUIManager;
#endif
