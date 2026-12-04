// C:\EEX\Empire Earth\Graphics Thread\EEGraphics.h (RECONSTRUCTION). Whole in Rust (ee_game rts graphics.rs).
#ifndef EE_EEGRAPHICS_H
#define EE_EEGRAPHICS_H
#include <stdint.h>
#include "rust/game/records.h"
#include "rust/game/rts.h"
class GERasterizer;
class GESurface;
class GEViewport;
class EEMouse;
class TSEvent;
class UIManager;
class EEGraphics : public EeRtsGraphicsFields {
public:
    EEGraphics(GERasterizer* inRasterizer, unsigned long inScreen, EEMouse* inMouse, UIManager* inUIManager,
               long inThreadPriority);
    ~EEGraphics();
    static unsigned long Main(void* inGraphics);
    void Shutdown() { ee_rts_graphics_shutdown(this); }
};
extern EEGraphics* gGraphics;
class SEMixer;
extern SEMixer* gConductor;
extern GEViewport gViewport;
extern bool& gOrthographicView;
extern unsigned long& gGameWindowWidth;
extern unsigned long& gGameWindowHeight;
extern GEViewport gU4E8F08;
#endif
