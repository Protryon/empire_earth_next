#ifndef EE_EEMOUSE_H
#define EE_EEMOUSE_H
#include "rust/game/gamecpp.h"
#include "rust/game/records.h"
#include "rust/game/rts.h"
class GEScreen;
class EEMouse : public EeRtsMouseFields {
public:
    long Load(GEScreen* inScreen) { return ee_gamecpp_mo_load(this, inScreen); }
    long Release() { return ee_gamecpp_mo_release(this); }
};
extern EEMouse* gMouse;
#endif
