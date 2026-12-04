// EEAreaUtilities.h (RECONSTRUCTION; file name inferred; provisional names). Free functions of the Units group that
// collect map tiles and units around a point (0x24b556, 0x24c22a; cdecl). Requires lle/GE2DPoint.h, <vector>.
#ifndef EE_EEAREAUTILITIES_H
#define EE_EEAREAUTILITIES_H

class EEComplexUnit;
class EEUnit;
#include "lle/U2DRectangle.h"       // EEAIAStarBounds (exe view: no statics)

typedef U2DPoint<long> EETileCoordinate;

// 0x20d571 (EEUCBasicPriest.cpp): the faith a conversion of inUnit costs (provisional name)
long EEGetConversionCost(EEComplexUnit* inUnit);
bool EECanHeal(EEUnit* inUnit, EEComplexUnit* inTarget);
typedef U2DRectangle<long> EEAIAStarBounds;   // ee/EEAIAStarStorage.h

#endif
