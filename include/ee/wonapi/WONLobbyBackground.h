// Complete native Background value owner:20decimal/0x14 bytes; no vtable/base.
// Requires established WONAPI SmartPtr; Image/Component objects remain native-owned.
#ifndef EE_WONAPI_WONLOBBYBACKGROUND_H
#define EE_WONAPI_WONLOBBYBACKGROUND_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_gui/records.h" // EeWonBackgroundRec
#include "rust/won_gui/leafpaint.h" // Paint
namespace WONAPI {
class Image;
class Component;
class Graphics;
// Background's plain members (mColor, mBorderColor, mUseOffsets, mStretchImage, mWantGrabBG) are the record
// EeWonBackgroundRec (records.rs); the constructors give Init's defaults (0x335cb0): no colour, no border, a tiled
// image with offsets, no grab
class Background : public EeWonBackgroundRec {
public:
    SmartPtr<Image> mImage; //00
    SmartPtr<Component> mComponent; //10, end14
    Background(); //335cd0: the standard colour 13
    Background(Image*); //335cf0: a tiled image
    Background(int,int=-1); //335d80: a fill and border colour
    Background(Component*); //335db0: a painted component
    // 335e60: a stretched image alone, or the fill, border, tiled image and component (leafpaint.rs, its members in place)
    void Paint(Graphics& g,int x,int y,int w,int h,int xo=0,int yo=0) { ee_won_leaf_background(this, NULL, (intptr_t)&g, x, y, w, h, xo, yo); }
    #include EE_WON_DRV(Background_Background) // the drivers' members
    // Actual implicit copy/assignment/destruction retain/release bothSmartPtrs.
};
}
#endif
