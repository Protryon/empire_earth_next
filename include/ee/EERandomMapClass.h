// C:\EEX\Empire Earth\Random Map\EERandomMap.h, the exe's view (RECONSTRUCTION; file name inferred). The game's
// random map: RTTI EERandomMap (vtable 0x44c014), built by EERandomMap::CreateRandomMap 0x28655a for one generator
// PIM and thrown away afterwards. The random map is Rust now (ee_sim rmap object.rs, world lane round 1: the generator
// state EERandomMapData, a try's set-up and steps, the game's passes, PlaceWall and the retries); what the C++ keeps
// is the generator list and the two entry points.
#ifndef EE_EERANDOMMAPCLASS_H
#define EE_EERANDOMMAPCLASS_H

#include <vector>

class EEGameOptions;
class EEMap;
class EEPlayer;
class GE3DPoint;

class EERandomMap {
public:
    // 0x28655a: up to 11 tries with fresh seeds until the players can reach each other (cdecl)
    static long CreateRandomMap(EEGameOptions* inOptions, std::vector<EEPlayer*>& inPlayers, unsigned long inPlayer,
                                const UWideString& inGenerator, unsigned long inSeed, EEMap* inMap,
                                GE3DPoint& outLocation);
    // sRandomMapGenerators (0x565570: 0x38-byte entries of the name, the display name and the module) is ee_sim rmap
    // object.rs' generator list (ee/EERandomMapGenerators.h)
};

#include "rust/sim/rmap.h"

inline UWideString EERMGetGeneratorName(unsigned long inIndex) { return UWideString(ee_rmap_generator_text(inIndex, false)); }
inline long EERMFindGenerator(const UWideString& inName, unsigned long& outIndex) { return ee_rmap_find_generator(inName, &outIndex); }

#endif
