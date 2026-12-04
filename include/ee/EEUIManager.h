#ifndef EE_EEUIMANAGER_H
#define EE_EEUIMANAGER_H
#include "rust/game/records.h"
#include "rust/game/screens.h"
#include "lle/UIManager.h"
typedef void (*EEUIFErrorCallback)(UIForm* inForm);
typedef void (*EEUIFPasswordCallback)(const char* inPassword);
typedef UIManager EEUIManager;
inline void UIManager::DisplayMessage(const UWideString& inMessage, unsigned long inAlignment, UIForm* inForm, EEUIFErrorCallback inCallback, bool inFlag)
    { ee_screens_dialog_show(this, EE_SCREENS_DIALOG_MESSAGE, &inMessage, (uint32_t)inAlignment, inForm, reinterpret_cast<const void*>(inCallback), NULL, NULL, inFlag); }
inline void UIManager::DisplayPasswordPrompt(const UWideString& inMessage, unsigned long inAlignment, EEUIFPasswordCallback inCallback, bool inFlag)
    { ee_screens_dialog_show(this, EE_SCREENS_DIALOG_PASSWORD, &inMessage, (uint32_t)inAlignment, NULL, reinterpret_cast<const void*>(inCallback), NULL, NULL, inFlag); }
extern EEUIManager* gUIManager;
#endif
