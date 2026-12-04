#ifndef LLE_GEVIEWPORT_H
#define LLE_GEVIEWPORT_H
#include "lle/GERectangle.h"
#include "rust/render/records.h"
class GEViewport : public EeGeViewport {
public:
    GEViewport() { ee_ge_viewport_default(this); }
};
#endif
