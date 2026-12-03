// ConfigObject's members only the drivers use, cut from ee/wonapi/WONConfigObject.h and ConfigObject.cpp (WON lobby/net
// 43: the game binds no C++ member; its configs' typed values are Rust's, ee_won_lobby lobbyconf.rs): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// the eight hooks (WONConfigObject.h's until R6 WON round 54; the game's are cfgobject.rs's)
// The original ConfigObject vtable has these eight slots after its implicit virtual destructor.
virtual bool HandleInstruction(ConfigParser* p, const std::string& i)
{ return Ret(ee_won_cfgo_handle_instruction(this->mObj, p, B(i), i.length(), NULL)); }
virtual bool HandleValueInstruction(ConfigParser* p, const std::string& k, StringParser& v)
{ return Ret(ee_won_cfgo_handle_value_instruction(this->mObj, p, B(k), k.length(), (EeWonCfgStringParser*)&v, NULL)); }
virtual bool PreParse(ConfigParser*) { return true; } // the default hooks share one always-true function (0x7099f0)
virtual bool PostParse(ConfigParser*) { return true; }
virtual bool GetKeyValue(const std::string& k, std::string& out) { return ee_won_cfgo_get_key_value(this->mObj, B(k), k.length(), Sink, &out); }
virtual void Reset(bool inResetName) { ee_won_cfgo_reset(this->mObj, inResetName); }
virtual void GetAllKeyValues(std::string& out) { ee_won_cfgo_get_all_key_values(this->mObj, Sink, &out); }
virtual int SetKeyValue(const std::string& k, StringParser& v) { return ee_won_cfgo_set_key_value(this->mObj, B(k), k.length(), (EeWonCfgStringParser*)&v); }
// Registers a key bound to the given variable with a default (a string list also with an additive flag)
void KeyAdd(const char* key, bool& value, bool initial) { this->RegisterKeyValue(key, ee_won_cfgval_bool(&value, initial)); }
void KeyAdd(const char* key, unsigned short& value, unsigned short initial) { this->RegisterKeyValue(key, ee_won_cfgval_u16(&value, initial)); }
void KeyAdd(const char* key, std::string& value, const char* initial) { this->RegisterKeyValue(key, ee_won_cfgval_string(&value, (const uint8_t*)initial)); }
void KeyAdd(const char* key, std::wstring& value, const wchar_t* initial) { this->RegisterKeyValue(key, ee_won_cfgval_wstring(&value, initial)); }
void KeyAdd(const char* key, std::list<std::string>& value, const char* initial, bool additive)
{ this->RegisterKeyValue(key, ee_won_cfgval_string_list(&value, initial, false, additive)); }
// WON SDK typed key registration (TitleConfig's two, before WON round 22)
void RegisterIntValue(const char* theKey, int& theInt, int theDefVal = 0) { this->RegisterKeyValue(theKey, ee_won_cfgval_int(&theInt, theDefVal)); }
void RegisterIntListListValue(const char* theKey, std::list<std::list<int> >& theIntListList, const char* theDefVal = NULL, bool additive = false)
{ this->RegisterKeyValue(theKey, ee_won_cfgval_int_list_list(&theIntListList, theDefVal, false, additive)); }

// ---- the typed values' C++ targets (cfgval.rs's host): one statement each on a std::string, std::wstring or list
typedef std::list<std::string> CfgStrings;
typedef std::list<std::list<int> > CfgIntLists;
static intptr_t CfgValHost(EeWonCfgValOp op, void* t, intptr_t a, intptr_t b, intptr_t c)
{
    typedef EeWonCfgValOp O;
    std::string* s = static_cast<std::string*>(t);
    std::wstring* w = static_cast<std::wstring*>(t);
    CfgStrings* l = static_cast<CfgStrings*>(t);
    CfgIntLists* ll = static_cast<CfgIntLists*>(t);
    switch (op) {
    case O::StrSet: s->assign((const char*)a, (size_t)b); return 0;
    case O::StrSetC: *s = (const char*)a; return 0;
    case O::StrErase: s->erase(); return 0;
    case O::StrOut: ((EeWonByteSink)a)((void*)b, (const uint8_t*)s->data(), s->length()); return 0;
    case O::StrCopy: *s = *(const std::string*)a; return 0;
    case O::WStrSet: w->assign((const wchar_t*)a, (size_t)b); return 0;
    case O::WStrSetC: *w = (const wchar_t*)a; return 0;
    case O::WStrErase: w->erase(); return 0;
    case O::WStrOut: ((void (*)(void*, const void*, size_t))a)((void*)b, w->data(), w->length()); return 0;
    case O::WStrCopy: *w = *(const std::wstring*)a; return 0;
    case O::ListClear: l->clear(); return 0;
    case O::ListPush: l->push_back(std::string((const char*)a, (size_t)b)); return 0;
    case O::ListCount: return (intptr_t)l->size();
    case O::ListOut: ((EeWonByteSink)b)((void*)c, (const uint8_t*)std::next(l->begin(), a)->data(), std::next(l->begin(), a)->length()); return 0;
    case O::ListCopy: *l = *(const CfgStrings*)a; return 0;
    case O::LlClear: ll->clear(); return 0;
    case O::LlPushGroup: ll->push_back(std::list<int>()); return 0;
    case O::LlPushInt: ll->back().push_back((int)a); return 0;
    case O::LlCount: return (intptr_t)ll->size();
    case O::LlGroupCount: return (intptr_t)std::next(ll->begin(), a)->size();
    case O::LlGet: return *std::next(std::next(ll->begin(), a)->begin(), b);
    case O::LlCopy: *ll = *(const CfgIntLists*)a; return 0;
    }
    return 0;
}
static inline const bool sCfgValHostSet = (ee_won_cfgval_set_host(CfgValHost), true);
