// ConfigObject::Host's hook cases, cut from ee/wonapi/WONLobbyConfig.h (R6 WON round 54: the game's plain groups'
// hooks are cfgobject.rs's base, its classes' their crates' game hooks): included in the switch when EE_WON_DRIVER is
// defined (tools/xbuild.py build_won_test)
    // the hooks: what the original's frames let through is recorded in the exception channel for the Rust caller
    case Op::ObjPreParse: return WON_GUARDED(obj->PreParse((ConfigParser*)a));
    case Op::ObjPostParse: return WON_GUARDED(obj->PostParse((ConfigParser*)a));
    case Op::ObjHandleInstruction: return WON_GUARDED(obj->HandleInstruction((ConfigParser*)a, std::string((const char*)b, (size_t)c)));
    case Op::ObjHandleValueInstruction: return WON_GUARDED(obj->HandleValueInstruction((ConfigParser*)a, std::string((const char*)b, (size_t)c), *(StringParser*)d));
    case Op::ObjReset: return WON_GUARDED_V(obj->Reset(a != 0));
