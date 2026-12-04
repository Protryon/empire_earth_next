// EEUserInterface.h: EEGraphics and gUserInterface (backed by Rust ee_game).
#ifndef EE_EEUSERINTERFACE_H
#define EE_EEUSERINTERFACE_H
#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/game/screens.h"
#include "lle/UIForm.h"
class EEMouse; class GERasterizer; class GEViewport; class UIManager;
class EEGraphics : public EeRtsGraphicsFields {
public:
    EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager, long inThreadPriority);
    ~EEGraphics();
    static unsigned long Main(void* inGraphics);
};
extern EEGraphics* gGraphics;
extern GEViewport gViewport;
class EEUserInterface : public EeScreensUserInterfaceFields {
public:
    EEUserInterface() { ee_screens_ui_construct(this); }
    ~EEUserInterface() { ee_screens_ui_destroy(this); }
};
#endif
