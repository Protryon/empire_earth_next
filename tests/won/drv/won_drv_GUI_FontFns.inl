// the fonts by a FontDescriptor, cut from ee/wonapi/WONLobbyGUI.h (R6 WON round 55): included at namespace scope
// after Window and Font when EE_WON_DRIVER is defined
inline bool operator!=(const FontDescriptorView& a, const FontDescriptor& b) { return FontDescriptor(a) != b; }
inline SmartPtr<Font> Window::GetFont(const FontDescriptor& d) { return (Font*)ee_won_win_get_font(this->mWinObj.p, this->mFontMap.p, (intptr_t)&d, (const uint8_t*)d.mFace.data(), d.mFace.size(), d.mStyle, d.mSize); }
inline SmartPtr<Font> Component::GetFont(const FontDescriptor& d) { return this->GetRoot()->GetFont(d); }
