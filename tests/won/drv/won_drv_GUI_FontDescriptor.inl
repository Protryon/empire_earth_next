// FontDescriptor, cut from ee/wonapi/WONLobbyGUI.h (R6 WON round 55: no game unit makes one; the game's font
// config keeps its face in compcfg.rs): included at namespace scope when EE_WON_DRIVER is defined
// a font by its face, style and size
struct FontDescriptor {
    std::string mFace;
    int mStyle;
    int mSize;
    FontDescriptor() : mStyle(0), mSize(0) { } // the descriptor is 0x18 bytes
    FontDescriptor(const std::string& theFace, int theStyle, int theSize) : mFace(theFace), mStyle(theStyle), mSize(theSize) { }
    // the same size, style and face without case (fontmap.rs, whose key order was operator<; R6 WON GUI round 35)
    bool operator==(const FontDescriptor& o) const //326840
    { return ee_won_font_desc_same((const uint8_t*)this->mFace.data(), this->mFace.size(), this->mStyle, this->mSize, (const uint8_t*)o.mFace.data(), o.mFace.size(), o.mStyle, o.mSize); }
    bool operator!=(const FontDescriptor& o) const { return !(*this == o); } //326880
};
