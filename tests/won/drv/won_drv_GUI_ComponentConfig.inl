// ComponentConfig's members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h (R6 WON round 55: the media
// kinds' calls are cfgbody.rs's bodies, run by cfggame.rs in the game): included in its class body when
// EE_WON_DRIVER is defined
    Image* GetImage(); // an image kind's (the filter's 0x38cc80 builds its native image)
    Font* GetFont(); // 0x38a300; recalculates the font on demand
    void SetFont(Font*); //38a3e0
