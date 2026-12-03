// ComponentConfig's members only the drivers use, cut from ee/wonapi/WONLobbyGUI.h (R6 WON round 55: the media
// kinds' calls are cfgbody.rs's bodies, run by cfggame.rs in the game): included in its class body when
// EE_WON_DRIVER is defined
    Image* GetImage(); // an image kind's (the filter's 0x38cc80 builds its native image)
    Font* GetFont(); // 0x38a300; recalculates the font on demand
    void SetFont(Font*); //38a3e0
    explicit ComponentConfig(EeWonCfgKind inKind = EeWonCfgKind::Component);
    virtual ~ComponentConfig(); // (its ConfigObject hooks, Virtual24 and GetNamedValue: compcfg.rs, R6 WON round 54)
    virtual void SetComponent(Component* c) { ee_won_cfg_set_component(this, c); } // (compcfg.rs)
