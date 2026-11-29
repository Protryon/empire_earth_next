// Image buttons with a caption; CrossPromotionButton shows the cross-promotion image and opens its link
#ifndef EE_WONAPI_WONLOBBYCROSSPROMOTION_H
#define EE_WONAPI_WONLOBBYCROSSPROMOTION_H
#include "ee/wonapi/WONLobbyResource.h"
#include "ee/wonapi/WONLobbyImageButton.h"
namespace WONAPI {
class ImageTextButton : public ImageButton {
public:
    ImageTextButton(const GUIString& = "");
    void Paint(Graphics&);
    bool HandleActivate();
    SmartPtr<Font> mFont; // 0x5c
    GUIString mText; // 0x60
    GUIString mBrowse; // 0x64
    EE_WON_COMP_HOOKS(ImageTextButton, EE_WCH_Paint EE_WCH_HandleActivate)
};
class CrossPromotionButton : public ImageTextButton {
public:
    CrossPromotionButton(); // 0x7c96a0; object size 0x70
    void HandleSetCrossPromotion(ComponentEvent*);
    void SetDefaultImage(Image*);
    void HandleComponentEvent(ComponentEvent*);
    SmartPtr<Image> mDefaultImage; // 0x68
    void SetDefaultBrowse(const GUIString& inBrowse) { this->mDefaultBrowse=inBrowse; }
    GUIString mDefaultBrowse; // 0x6c
    EE_WON_COMP_HOOKS(CrossPromotionButton, EE_WCH_HandleComponentEvent)
};
}
#endif
