// the members only the drivers use, cut from ee/wonapi/WONLobbyImageDecoder.h's MultiImageDecoder (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    bool GetImageAttributes(const char* p,ImageAttributes& a)
    { int wh[2]; if(!this->Run(EeWonImgDecoderRun::Attributes,NULL,p,wh)) return false; a.mWidth=wh[0]; a.mHeight=wh[1]; return true; }
