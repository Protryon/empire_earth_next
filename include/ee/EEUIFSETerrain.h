// C:\EEX\Empire Earth\Scenario Editor\EEUIFSETerrain.h (RECONSTRUCTION; file name inferred). The
#ifndef EE_EEUIFSETERRAIN_H
#define EE_EEUIFSETERRAIN_H
#include "rust/game/screens.h"   // ee_screens_setlb_call
#include "lle/UIListBox.h"
#include "lle/GEText.h"
#include "lle/GEBitmap.h"
struct EESEUITTData {
    UWideString mName;                      // +0x00
    GETexture* mTexture = NULL;             // +0x14 (referenced; the dtor dereferences it)
    long mColorSet = 0;                     // +0x18 the colour list's line for this terrain
};
static_assert(sizeof(EESEUITTData) == sizeof(EeScreensSeTerrainLine) &&
                  offsetof(EESEUITTData, mTexture) == offsetof(EeScreensSeTerrainLine, texture) &&
                  offsetof(EESEUITTData, mColorSet) == offsetof(EeScreensSeTerrainLine, color_set) &&
                  sizeof(std::vector<GEColor>) == 3 * sizeof(void*),
              "editor_setlb_direct.rs's lines");
class EESEUITerrainColorLB : public UIListBox<std::vector<GEColor> > {
public:
    EESEUITerrainColorLB(unsigned long inId, std::vector<std::vector<GEColor> >& inData, unsigned long inLineHeight,
                         bool inAutoSelect, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                         unsigned long inBorderThickness)
        : UIListBox<std::vector<GEColor> >(inId, inData, inLineHeight, inAutoSelect, inRectangle, inForm, inIndex,
                                            inBorderThickness, EeUiListKind::TerrainColor)
    {
    }
};
class EESEUITerrainTypeLB : public UIListBox<EESEUITTData> {
public:
    EESEUITerrainTypeLB(unsigned long inId, std::vector<EESEUITTData>& inData,
                        const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex,
                        unsigned long inBorderThickness)
        : UIListBox<EESEUITTData>(inId, inData, 0x10, false, inRectangle, inForm, inIndex, inBorderThickness,
                                  EeUiListKind::TerrainType) {}
};
#endif
