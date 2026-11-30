// C:\EEX\Empire Earth\User Interface Thread\EEUIMiniMap.h (RECONSTRUCTION; file name inferred).
// The mini-map control of the main game form and the scenario editor (RTTI EEUIMiniMap > UIControl; vtable 0x44b8b4,
// 34 slots; `new` at 0x274772 (the control factory) and 0x19d81d (the scenario editor's +0x238)). It draws the
// terrain and world textures of gMiniMap as two GEBitmaps, the camera's view as four lines and the flare of an
// EEMSendFlare as a blinking bitmap; a right click (or a left drag) posts the EEAMiniMap action (mode 1 / 0), a left
// click with the flare cursor (gMouse +0x98 == 0x16) sends the flare. EEUIMiniMap.cpp is 0x2753b1..0x276442 (the
// statics' `$E` chains, ctor, ??_G, dtor, then the members in address order, EEAMiniMap's inline ctor last).
// Layout from the ctor; provisional names. Requires lle/UIControl.h, lle/GELine.h, lle/GEBitmap.h.
#ifndef EE_EEUIMINIMAP_H
#define EE_EEUIMINIMAP_H

#include "ee/EEUIRustControl.h"
#include "rust/game/records.h"

class EEMiniMap;

class EEUIMiniMap : public EEUIRustControl, public EeScreensMiniMapFields {
public:
    EEUIMiniMap(const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inId,
                unsigned long inBorderThickness)
        : EEUIRustControl(inId, inRectangle, inForm, inIndex, inBorderThickness, EE_SCREENS_RC_MINI_MAP), EeScreensMiniMapFields()
    {
        ee_screens_mm_construct((uintptr_t)this, (uintptr_t)&inRectangle, (uint32_t)inBorderThickness);   // (mini_map_calls.rs)
    }
    // Destroys the mini map control and its click action
    virtual ~EEUIMiniMap() { ee_screens_mm_destroy((uintptr_t)this); }
    // CopyData (+0x14), DrawPolygons (+0x18: ee_screens mini_map.rs' plan, the terrain, the units, the flare and the
    // camera outline clipped to the map), SetLocation (+0x6c: the control and its map origin), the left press,
    // release and drag (centring the camera, or the flare) and the right press and release (the mini map action):
    // ee_screens mini_map_calls.rs and mini_map.rs, by the kind (EEUIRustControl's overrides)
    // 0x275a2d (Empire Earth.cpp 0x13fcc1): the three bitmaps and the flare texture (provisional name)
    // Creates the terrain, units and flare bitmaps and loads the flare texture
    static void LoadMedia() { ee_screens_mm_load_media(); }
    // 0x275b67 (0x140d23): releases them (provisional name)
    // Releases the terrain, units and flare bitmaps
    static void UnloadMedia() { ee_screens_mm_unload_media(); }
    // 0x276236 (5 callers: EEMiniMap 0x11f0a1, EEWorld 0x13a308, the scenario editor): the bitmaps' textures, texture
    // coordinates and sBounds from inMiniMap's transformations, gMiniMapTransformation = its +0x64 (provisional name)
    // Points the mini map bitmaps at a new map's terrain and units textures and recomputes the map bounds (the numbers:
    // ee_screens mini_map.rs)
    // (mini_map_calls.rs)
    static void Update(EEMiniMap* inMiniMap) { ee_screens_mm_update((uintptr_t)inMiniMap); }
    static GERectangle sBounds;
    GE2DPoint mOrigin;                      // +0x0a0 the map's top-left (the location plus the border)
    GELine mLines[4];                       // +0x0a8 the camera view's edges
};

#endif
