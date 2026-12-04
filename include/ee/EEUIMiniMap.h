// Rust-allocated mini-map control (ee_game screens ui_make.rs); static media/update hooks for C++ callers.
#ifndef EE_EEUIMINIMAP_H
#define EE_EEUIMINIMAP_H
#include "rust/game/screens.h"
class EEMiniMap;
class EEUIMiniMap {
public:
    static void LoadMedia() { ee_screens_mm_load_media(); }
    static void UnloadMedia() { ee_screens_mm_unload_media(); }
    static void Update(EEMiniMap* inMiniMap) { ee_screens_mm_update((uintptr_t)inMiniMap); }
};
#endif
