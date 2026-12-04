// EmpireEarth.h: game globals defined by Empire Earth.cpp.
#ifndef EE_EMPIREEARTH_H
#define EE_EMPIREEARTH_H
#include "ee/EECivUpgrade.h"
#include <stdint.h>

class GE2DPoint;
class GE3DPoint;
class UResourceFile;
class EEUserInterface;
class EEPlayer;
class EETile;
class UWideString;
class UString;
class GERasterizer;
class GETextureManager;
class GEModelManager;
class FSPath;
class GEWindow;
class GEFont;
template <class T> class U2DPoint;
typedef U2DPoint<long> EETileCoordinate;

extern UResourceFile* gResource;
extern EEUserInterface* gUserInterface;
extern UString gSavedGameExtension;
extern UString gScenarioExtension;
extern long& gDifficultyLevel;
extern bool gFreeCamera;
extern UWideString& gPlayerName;
extern UWideString gGameVersion;
extern uint32_t gBinaryChecksum;
extern char gEmptyString[];
extern unsigned long& gTexturePixelDepth;
extern UString gMultiplayerString;
extern UWideString gCampaignAOCRoman;
extern UWideString gCampaignAOCPacific;
extern UWideString gCampaignAOCAsian;
extern UWideString gCampaignEEDemo;
extern UWideString gCampaignEELearning;
extern GERasterizer* gRasterizer;
extern unsigned long& gScreenIndex;
extern GETextureManager* gTextureManager;
extern GEModelManager* gModelManager;
extern unsigned long& gEffectDetail;
extern UString gDataPreLoadingThreadName;
extern FSPath* gDataPath;
extern UWideString gU52A280;
extern UWideString gU530BC8;
extern GEWindow* gGameWindow;
extern GEFont* gFontTahoma10;

bool EECanPlace(EEPlayer* inPlayer, long inType, GE3DPoint* inLocation, long inX, long inY, bool inSkipPlayerChecks, long inIgnoreOwner);
bool EEPointUnitOrTileXY(const GE2DPoint& inPoint, EETile*& outTile, long& outX, long& outY, bool inFlag);
bool EEPointUnitOrTile(const GE2DPoint& inPoint, EETile*& outTile, GE3DPoint& outPoint, bool inFlag);
void EELoadSound(const UString& inName, unsigned long inType, unsigned long& outSample, unsigned long& outInstance, unsigned long inFlag);

#endif
