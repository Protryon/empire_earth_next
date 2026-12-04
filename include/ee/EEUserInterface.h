// EEUserInterface.h: EEGraphics and gUserInterface (backed by Rust ee_game).
#ifndef EE_EEUSERINTERFACE_H
#define EE_EEUSERINTERFACE_H
#include <stdint.h>
#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/data/tables.h"
#include "rust/game/screens.h"
#include "ee/EEWorldConstants.h"
#include "rust/sim/records.h"
#include "rust/sim/scenario.h"
#include "platform/PlatWindow.h"
#include "lle/UIEvent.h"
class EEAction; class EEMouse; class GEColor; class GERasterizer; class GEViewport; class SEMixer; class UIForm; class UIManager; class UWideString;
class EEGraphics : public EeRtsGraphicsFields {
public:
    EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager, long inThreadPriority);
    ~EEGraphics();
    static unsigned long Main(void* inGraphics);
    void Shutdown() { ee_rts_graphics_shutdown(this); }
};
extern EEGraphics* gGraphics;
extern SEMixer* gConductor;
extern GEViewport gViewport;
extern bool& gOrthographicView;
extern GEViewport gU4E8F08;
class EEUserInterface : public EeScreensUserInterfaceFields {
public:
    EEUserInterface() { ee_screens_ui_construct(this); }
    ~EEUserInterface() { ee_screens_ui_destroy(this); }
    long Post(unsigned long inMessage, const void* inParameter1 = NULL, const void* inParameter2 = NULL)
        { return ee_screens_ui_post(this, (uint32_t)inMessage, const_cast<void*>(inParameter1), const_cast<void*>(inParameter2)); }
    void PostAction(EEAction* inAction) { ee_screens_actions_post(inAction); }
    void UpdateJITManufacturing() { this->Post(0x416); }
    long AddChatLogEntry(const GEColor& inColor, const UWideString& inName, const UWideString& inText, unsigned long inTime, unsigned long inType)
        { return this->Post(0x418, (void*)ee_screens_chat_entry_new(EeScreensChatLogHead{{inColor.mRed, inColor.mGreen, inColor.mBlue}, (uint32_t)inType, (uint32_t)inTime}, (const char*)inName, (const char*)inText), NULL); }
    long AddChatLogEntry(const UWideString& inText, long)
        { return this->AddChatLogEntry(GEColor(1.0f, 1.0f, 1.0f), " > ", inText, ee_data_world_entry((uint32_t)kWorldChatLogDisplayTime).mLongValue * 3, 2); }
};
long EEProcessTimerExpired();
#endif
