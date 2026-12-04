// EmpireEarth.h: game globals defined by Empire Earth.cpp.
#ifndef EE_EMPIREEARTH_H
#define EE_EMPIREEARTH_H
#include "ee/EECivUpgrade.h"
#include <stdint.h>

class GE2DPoint; class GE3DPoint; class UResourceFile; class EEUserInterface;
class EETile; class UWideString; class UString; class GERasterizer;
class FSPath; class GEWindow;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileCoordinate;

extern UResourceFile* gResource;
extern EEUserInterface* gUserInterface;
extern UString gSavedGameExtension, gScenarioExtension, gDataPreLoadingThreadName, gMultiplayerString;
extern UWideString gGameVersion, gCampaignAOCRoman, gCampaignAOCPacific, gCampaignAOCAsian, gCampaignEEDemo, gCampaignEELearning, gU52A280, gU530BC8;
extern uint32_t gBinaryChecksum;
extern char gEmptyString[];
extern GERasterizer* gRasterizer;
extern unsigned long &gEffectDetail, &gTexturePixelDepth;
extern FSPath* gDataPath;
extern GEWindow* gGameWindow;

bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag);
#endif
