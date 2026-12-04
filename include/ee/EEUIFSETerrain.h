#ifndef EE_EEUIFSETERRAIN_H
#define EE_EEUIFSETERRAIN_H
#include "rust/game/screens.h"
#include "lle/UIListBox.h"
struct EESEUITTData { UWideString mName; GETexture* mTexture = NULL; long mColorSet = 0; };
static_assert(sizeof(EESEUITTData) == sizeof(EeScreensSeTerrainLine) && offsetof(EESEUITTData, mTexture) == offsetof(EeScreensSeTerrainLine, texture) &&
              offsetof(EESEUITTData, mColorSet) == offsetof(EeScreensSeTerrainLine, color_set) && sizeof(std::vector<GEColor>) == 3 * sizeof(void*), "editor_setlb_direct.rs");
class EESEUITerrainColorLB : public UIListBox<std::vector<GEColor> > {
public:
    EESEUITerrainColorLB(unsigned long inId, std::vector<std::vector<GEColor> >& inData, unsigned long inLineHeight, bool inAutoSelect,
                         const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIListBox<std::vector<GEColor> >(inId, inData, inLineHeight, inAutoSelect, inRectangle, inForm, inIndex, inBorderThickness, EeUiListKind::TerrainColor) {}
};
class EESEUITerrainTypeLB : public UIListBox<EESEUITTData> {
public:
    EESEUITerrainTypeLB(unsigned long inId, std::vector<EESEUITTData>& inData, const GERectangle& inRectangle, UIForm* inForm, unsigned long inIndex, unsigned long inBorderThickness)
        : UIListBox<EESEUITTData>(inId, inData, 0x10, false, inRectangle, inForm, inIndex, inBorderThickness, EeUiListKind::TerrainType) {}
};
#endif
