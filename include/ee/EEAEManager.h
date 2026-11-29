// EEAEManager.h (RECONSTRUCTION; file name inferred). The area-effect manager (RTTI EEAEManager; vtable 0x44bb40, ctor
// 0x27adb0; EEAEManager.cpp, named by its "fix me in EEAEManager.cpp!" message). The game's instance is a
// global object at 0x52f638 (provisional name). Only what the decompiled units call (provisional names).
#ifndef EE_EEAEMANAGER_H
#define EE_EEAEMANAGER_H
class FSFile;

#include "ee/EEAreaEffect.h"

// port (player/tech round 8): the members are the Rust record EeAreaEffectManagerFields (the templates by index,
// +0x04, and the active effects, +0x14, as Rust-owned arrays: ae_direct.rs; EESelectedGroup::ShowSelectionAreas
// 0x2095c7 reads mTemplates.mItems[i]->mRadius). The game's object's storage is Rust's (gamecpp global_objects.rs).
class EEAEManager : public EeAreaEffectManagerFields {
public:
    // Reads the area-effect templates from the area-effect file (an empty slot for records with id 0); returns 3
    // when a template fails to initialize
    long Load(FSFile* inFile) { return ee_screens_aes_load_templates(this, inFile); } // original-backed 0x27b079; caller1414a3, FSFile IO proof
    // Creates the area-effect manager with no templates or effects
    // 0x27adb0 (Empire Earth.cpp's chain)
    EEAEManager() : EeAreaEffectManagerFields() {}
    // Destroys the manager, releasing every template and effect
    ~EEAEManager() { ee_screens_aem_destroy(this); }
    // 0x27b4f3: whether an area effect of inKind covers tile (inX, inY) for inPlayer
    // Tells whether an effect of the kind covers a tile and affects the player
    bool HasAreaEffect(long inKind, long inX, long inY, long inPlayer)
    {
        return ee_screens_aem_find(this, inKind, (float)inX, (float)inY, (unsigned long)inPlayer, false, NULL) != NULL;
    }
    // 0x27b50d: the same test with the other mode of 0x27b4ce (last argument true)
    // Tells whether an immunity effect of the kind covers a tile against the player
    bool HasAreaEffect2(long inKind, long inX, long inY, long inPlayer)
    {
        return ee_screens_aem_find(this, inKind, (float)inX, (float)inY, (unsigned long)inPlayer, true, NULL) != NULL;
    }
    // 0x27b4a2: whether 0x27b3d2 finds an area effect of inKind at (inX, inY) for inPlayer
    // (EEE2DMarchingIcons::IsIconShown passes its unit's list) (provisional name; types inferred)
    // Tells whether any active effect of the kind covers the point for the player
    bool HasEffect(long inKind, float inX, float inY, unsigned long inPlayer, bool inMode, EeAreaEffectList* inList)
    {
        return static_cast<EEAreaEffect*>(ee_screens_aem_find(this, inKind, inX, inY, inPlayer, inMode, inList)) != NULL;
    }
    // 0x27ae3a: the unit's area effects over inRadius around inLocation (EEComplexUnit::ApplyAreaEffects) (provisional
    // name)
    // Adds the list's effects to every living unit they cover around a location (a radius-0 effect: to every
    // unit of every player); a healing effect skips its own unit and shows on the units it covers
    void CollectEffects(float inRadius, GE2DPoint& inLocation, unsigned long inPlayerID, EeAreaEffectList* inList, EEComplexUnit* inUnit)
    {
        ee_screens_aem_collect(inRadius, inLocation.mX, inLocation.mY, inPlayerID, inList, inUnit);
    }

};

extern EEAEManager gAEManager;

// port (save version 0.256, EEPWorldHelper): the units' own area effects' locations, the effects acting on each unit
// and the active list (EEAEManager.cpp), which the original rebuilt only at the next area-effect tick
inline void EEAESaveRunningState(FSFile& outFile) { ee_screens_aes_save(&outFile); }

#endif
