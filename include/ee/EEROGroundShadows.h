// C:\EEX\Empire Earth\Graphics Thread\EEROGroundShadows.h (RECONSTRUCTION; file name inferred).
// The ground shadows' render object (RTTI EEROGroundShadows > EERenderObject > RTSRenderObject, vtable 0x4413f0;
// EEROGroundShadows.cpp 0x111dae..0x11251f; its draws are ee_gfx shadows.rs's). No members of its own. Requires ee/EERenderObject.h, ee/EERenderLists.h.
#ifndef EE_EEROGROUNDSHADOWS_H
#define EE_EEROGROUNDSHADOWS_H

#include "ee/EERenderObject.h"
class EEROGroundShadows : public EERenderObject {
public:
    // Creates the ground shadows' render object
    EEROGroundShadows() {  }
    // Destroys the ground shadows' render object
    // +0x10 (??_G 0x111dc0; dtor 0x111ddc)
    virtual ~EEROGroundShadows() {  }
    // Prepares the frame and fills the render lists of shadows and units
    // +0x00 0x111de7: Fn10C036, then EERenderObject::Fn10EABE
    virtual void FrameStarting()
    {
        ee_gamecpp_ro_fn10c036(static_cast<EERenderObject*>(this));
        ee_gamecpp_ro_fill_render_lists(static_cast<EERenderObject*>(this));
    }
    // +0x04 (empty, ICF-shared 0xe123d)
    virtual void SceneStarting() {  }
    // Draws the static shadows and unit shadows (when ground shadows are on), then the effects' ground pass (queue 0)
    // per texture (gamecpp ro_views.rs over the frame's lists; ee_gfx shadows.rs)
    // +0x08 0x11207f: the shadows and the effects of queue [0]
    virtual void RenderScene() { ee_gamecpp_gs_render_scene(); }
    // +0x0c (empty, ICF-shared 0xe123d)
    virtual void FrameDone() {  }

    // DrawShadows (0x1121c8), DrawUnitShadows (0x1122bb) and the space-tile test (0x11246b): ee_gfx shadows.rs
};

#endif
