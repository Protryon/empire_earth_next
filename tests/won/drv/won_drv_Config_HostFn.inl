// ConfigObject's host, cut from ee/wonapi/WONLobbyConfig.h (R6 WON round 55: the game's is cfgobject.rs game_host):
// included at namespace scope when EE_WON_DRIVER is defined
// ---- ConfigObject's host (ee_won cfgobject.rs EeWonCfgoOp; AsyncOp.cpp's until R6 WON lobby and network round 44):
// the members and new ConfigObject (the references, the factories, the group
// pointers and the values are cfgobject.rs's own since round 46)
static_assert(sizeof(StringParser) == sizeof(EeWonCfgStringParser), "the Rust view of a StringParser");
static_assert(offsetof(StringParser, mPos) == offsetof(EeWonCfgStringParser, pos), "the cursor");
static_assert(offsetof(StringParser, mWide) == offsetof(EeWonCfgStringParser, wide), "the unit flag");

inline intptr_t ConfigObject::Host(EeWonCfgoOp op, void* o, intptr_t a, intptr_t b, intptr_t c, intptr_t d, void*)
{
    typedef EeWonCfgoOp Op;
    ConfigObject* obj = static_cast<ConfigObject*>(o);
    switch (op) {
    case Op::ObjNew: return (intptr_t)new ConfigObject;
    case Op::ObjRust: return (intptr_t)obj->mObj;
    case Op::ObjSetParent: obj->mParent = (ConfigObject*)a; return 0;
    case Op::ObjSetName: (a ? obj->mBaseName : obj->mName).assign((const char*)b, (size_t)c); return 0;
    #include EE_WON_DRV(Config_Host) // the hooks (the drivers'; the game's are cfgobject.rs's, R6 WON round 54)
    default: return 0;
    }
}
