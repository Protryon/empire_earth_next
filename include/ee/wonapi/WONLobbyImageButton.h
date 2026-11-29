#ifndef EE_WONLOBBYIMAGEBUTTON_H
#define EE_WONLOBBYIMAGEBUTTON_H
#include "ee/wonapi/WONLobbyGUI.h"
namespace WONAPI {
enum ImageButtonType { ImageButtonType_Normal, ImageButtonType_Over, ImageButtonType_Down,
    ImageButtonType_Disabled, ImageButtonType_Checked, ImageButtonType_None };
// ImageButton (0x5c bytes, with RTTI): five owned images and a stretch flag.
class ImageButton : public Button {
protected:
    virtual ~ImageButton(); // explicit destructor (stores its own vptr), at 0x006f7e20
public:
    SmartPtr<Image> mImages[5]; //44..54 (read by ImageButton.cpp's host for leafpaint.rs)
    bool mStretch; //58
    ImageButton(); //2f7d70
    void SetImage(ImageButtonType type,Image* image) { this->mImages[type]=image; } // inline (used at 0x0078ad5d)
    void GetDesiredSize(int&,int&); //2f7e80, GetDesiredSize
    void Paint(Graphics&); //2f7ed0
    EE_WON_COMP_HOOKS(ImageButton, EE_WCH_GetDesiredSize EE_WCH_Paint)
};

// MiscUtil 0x006a30e0 (its pre-browse callback was never set): the system's handler opens the URL, not the
// registry's .html command; whether it was opened
inline bool Browse(const std::string& inURL) { return PlatOpenURL(inURL.c_str()) != 0; }
// where leafpaint.rs reads the images and the stretch flag in place (records.rs, R6 WON GUI round 46)
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Winvalid-offsetof"
EE_WON_AT(ImageButton, mImages, EE_WON_IMAGE_BUTTON_IMAGES_AT) EE_WON_AT(ImageButton, mStretch, EE_WON_IMAGE_BUTTON_IMAGES_AT + 5 * EE_WON_P)
#pragma clang diagnostic pop
}
#endif
