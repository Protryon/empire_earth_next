// EmpireEarth.h: EEPointUnitOrTile (HARNESS_HOOKS) and EETileCoordinate.
#ifndef EE_EMPIREEARTH_H
#define EE_EMPIREEARTH_H
class GE2DPoint; class GE3DPoint; class EETile;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileCoordinate;
bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag);
#endif
