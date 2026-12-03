// the drivers' member of FontDescriptorView, cut from ee/wonapi/WONLobbyGUI.h (R6 WON round 55)
    operator FontDescriptor() const { return FontDescriptor(std::string(this->mFaceData, this->mFaceLen), this->mStyle, this->mSize); }
