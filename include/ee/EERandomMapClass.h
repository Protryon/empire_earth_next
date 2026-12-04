// EERandomMapClass.h
#ifndef EE_EERANDOMMAPCLASS_H
#define EE_EERANDOMMAPCLASS_H
#include <vector>

class EEGameOptions;
class EEMap;
class EEPlayer;
class GE3DPoint;

class EERandomMap {
public:
    static long CreateRandomMap(EEGameOptions* inOptions, std::vector<EEPlayer*>& inPlayers, unsigned long inPlayer,
                                const UWideString& inGenerator, unsigned long inSeed, EEMap* inMap,
                                GE3DPoint& outLocation);
};

#include "rust/sim/rmap.h"

inline UWideString EERMGetGeneratorName(unsigned long inIndex) { return UWideString(ee_rmap_generator_text(inIndex, false)); }
inline long EERMFindGenerator(const UWideString& inName, unsigned long& outIndex) { return ee_rmap_find_generator(inName, &outIndex); }
#endif
