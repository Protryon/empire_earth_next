// EEUserInterface.h: gUserInterface (backed by Rust ee_game::screens::ui_objects).
#ifndef EE_EEUSERINTERFACE_H
#define EE_EEUSERINTERFACE_H

#include "rust/game/records.h"
#include "rust/data/tables.h"
#include "rust/game/screens.h"
#include "ee/EEWorldConstants.h"
#include "rust/sim/records.h"
#include "rust/sim/scenario.h"
#include "ee/EEGraphics.h"
#include "platform/PlatWindow.h"
#include "lle/UIEvent.h"

class EEAction;
class GEColor;
class UIForm;
class UWideString;

class EEUserInterface : public EeScreensUserInterfaceFields {
public:
    EEUserInterface() { ee_screens_ui_construct(this); }
    ~EEUserInterface() { ee_screens_ui_destroy(this); }
    long Post(unsigned long inMessage, const void* inParameter1 = NULL, const void* inParameter2 = NULL)
    {
        return ee_screens_ui_post(this, (uint32_t)inMessage, const_cast<void*>(inParameter1), const_cast<void*>(inParameter2));
    }

    void PostAction(EEAction* inAction) { ee_screens_actions_post(inAction); }
    long CloseForm(UIForm* inForm) { return this->Post(0x419, inForm); }
    void UpdateJITManufacturing() { this->Post(0x416); }
    void PostLoadGameFailed(bool inFlag) { this->Post(0x430, NULL, (void*)inFlag); }
    void PostRefreshSavedGroup(long inX) { this->Post(0x435, (void*)(intptr_t)inX); }
    void SetLoadingText(long inX) { this->Post(0x40b, (void*)(intptr_t)inX); }

    long PostEvent(UIEvent* inEvent, UIForm* inForm) { return (long)ee_screens_ui_post_event(this, inEvent, inForm); }
    void PostScreenShot(long inX, bool inFlag1, bool inFlag2)
    {
        this->Post(0x41b, new EEScreenCapture{inX, NULL, NULL, inFlag2}, (void*)inFlag1);
    }
    long AddChatLogEntry(const GEColor& inColor, const UWideString& inName, const UWideString& inText,
                         unsigned long inTime, unsigned long inType)
    {
        return this->Post(0x418, (void*)ee_screens_chat_entry_new(EeScreensChatLogHead{{inColor.mRed, inColor.mGreen, inColor.mBlue}, (uint32_t)inType, (uint32_t)inTime}, (const char*)inName, (const char*)inText), NULL);
    }
    long AddChatLogEntry(const UWideString& inText, long inY)
    {
        return this->AddChatLogEntry(GEColor(1.0f, 1.0f, 1.0f), " > ", inText,
                                     ee_data_world_entry((uint32_t)kWorldChatLogDisplayTime).mLongValue * 3, 2);
    }
};

long EEProcessTimerExpired();

#endif
