// what only the drivers use of ee/wonapi/WONLobbyGUI.h's config helpers (R6 WON round 55): included at namespace
// scope when EE_WON_DRIVER is defined
// SafeConfigGetComponent of a Rust-made class without a view (its class k)
inline Component* SafeConfigGetMade(Component* c,EeWonMadeClass k,const char* name)
{ if (!ee_won_comp_made_is(c,k)) throw ConfigObjectException(std::string("Invalid ") + name); return c; }
typedef RawImage RawImage32;
// the original config classes' names (kinds of ComponentConfig: a container's is CfgNewOfKind(EeWonCfgKind::Container))
typedef ComponentConfig ContainerConfig, ImageConfig, StretchImageConfig, StretchCenterImageConfig, ImageFilterConfig,
    FontConfig, PercentLayoutConfig, ColorSchemeConfig;
