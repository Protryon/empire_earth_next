// EEMouse.h (RECONSTRUCTION). Whole in Rust (ee_game rts mouse.rs, gamecpp ro_views.rs).
#ifndef EE_EEMOUSE_H
#define EE_EEMOUSE_H
#include "rust/game/gamecpp.h"
#include "rust/game/records.h"
#include "rust/game/rts.h"
#include "rust/render/gfx.h"
class GEScreen;
class EEMouse : public EeRtsMouseFields {
public:
    long Load(GEScreen* inScreen) { return ee_gamecpp_mo_load(this, inScreen); }
    long Release() { return ee_gamecpp_mo_release(this); }
    void SetPosition(const GE2DPoint& inPosition) { this->mPosition = inPosition; ee_gfx_mouse_clamp(reinterpret_cast<EeGe2DPoint*>(&this->mPosition), reinterpret_cast<const EeGeRectangle*>(&this->mBounds)); }
};
extern EEMouse* gMouse;
#endif
