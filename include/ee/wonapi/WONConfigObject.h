// ConfigObject (0x54 bytes) declarations, moved from GUI.
#ifndef EE_WONAPI_WONCONFIGOBJECT_H
#define EE_WONAPI_WONCONFIGOBJECT_H
#include <string>
#include <list>
#include <map>
#include "ee/EEWonNet.h"
#include "rust/won_net/cfgobject.h"
#include "rust/won_net/cfgval.h"
#include "ee/wonapi/WONDriver.h"
#include "ee/wonapi/WONLobbyGuard.h" // WonThrow
namespace WONAPI {
class ConfigParser;
class StringParser;
class ConfigObject;
typedef ConfigObject* (*ConfigObjectFactory)();
// the typed values (ConfigValueBase and its templates, 12 to 24 bytes in the original) are Rust objects since R6 WON
// lobby and network round 35 (rust/crates/ee_won_net/src/cfgval.rs EeWonCfgVal, bound to the subclasses' members)
// a configuration object (0x54 bytes in the original: LobbyConfig's members started at +0x54). Its children, child
// iteration, registered key values and key groups and every method are ee_won's object (rust/crates/ee_won_net/src/
// cfgobject.rs; its host is in ee/wonapi/WONLobbyConfig.h): these are the forwards. The class keeps its vtable (its
// destructor), its name, base name and parent (the subclasses read them) and the typed
// values (cfgval.rs's, bound to the subclasses' members). An exception a hook let through, or one the Rust threw,
// waits in the WON exception channel (exc.rs) and is thrown again here, in the caller's frame (WonThrow).
class ConfigObject : public RefCount {
public:
    static void Sink(void* c, const uint8_t* b, size_t n) { static_cast<std::string*>(c)->append((const char*)b, n); }
    static const uint8_t* B(const std::string& s) { return (const uint8_t*)s.data(); }
    static bool Ret(int r) { if (r < 0) WonThrow(); return r != 0; }
    static intptr_t Host(EeWonCfgoOp, void*, intptr_t, intptr_t, intptr_t, intptr_t, void*);
    ConfigObject() : mParent(NULL) { this->mObj = ee_won_cfgo_new(this, &ConfigObject::Host); }
    virtual ~ConfigObject() { ee_won_cfgo_free(this->mObj); }
    // (its eight hooks, the original vtable's slots after the destructor, are the drivers' since R6 WON round 54:
    // the game's are Rust's, cfgobject.rs set_game_base and the classes' game hooks)
    #include EE_WON_DRV(Config_ConfigObject) // the drivers' members (the C++ members they bind)

    void CopyKeyValsFrom(ConfigObject* f) { ee_won_cfgo_copy_key_vals_from(this->mObj, f->mObj); } // ordered, ignoring case
    ConfigObject* NextChild() { return (ConfigObject*)ee_won_cfgo_next_child(this->mObj); }
    void RegisterKeyGroup(const char* k, ConfigObjectFactory f, SmartPtr<ConfigObject>* g = NULL)
    { ee_won_cfgo_register_key_group(this->mObj, (const uint8_t*)k, strlen(k), (intptr_t)f, (intptr_t)g, NULL); }
    void RegisterKeyGroup(const char* k, ConfigObject* o)
    { ee_won_cfgo_register_key_group(this->mObj, (const uint8_t*)k, strlen(k), 0, 0, o); }
    void Clear() { ee_won_cfgo_clear(this->mObj); }
    void Rewind() { ee_won_cfgo_rewind(this->mObj); }
    void AddChild(ConfigObject* c) { ee_won_cfgo_add_child(this->mObj, c); }
    size_t GetChildCount() { return ee_won_cfgo_child_count(this->mObj); }
    bool ReadGroupStart(ConfigParser& p, std::string& n, std::string& b)
    { return ee_won_cfgo_read_group_start(this->mObj, &p, Assign, &n, Assign, &b); }
    bool ParseTopLevel(ConfigParser& p, const char* f)
    { return Ret(ee_won_cfgo_parse_top_level(this->mObj, &p, (const uint8_t*)f, f ? strlen(f) : 0, NULL)); }
    bool ParseGroup(ConfigParser& p, bool c = true, bool s = false, bool pp = true, bool r = true)
    { return Ret(ee_won_cfgo_parse_group(this->mObj, &p, c, s, pp, r, NULL)); }
    bool SkipGroup(ConfigParser& p, bool c = true, bool r = true)
    { return Ret(ee_won_cfgo_skip_group(this->mObj, &p, c, r, NULL)); }
    bool IncludeFile(ConfigParser& p, const std::string& f, bool r = true)
    { return Ret(ee_won_cfgo_include(this->mObj, &p, false, B(f), f.length(), r, NULL)); }
    bool IncludeGroup(ConfigParser& p, const std::string& g, bool r = true)
    { return Ret(ee_won_cfgo_include(this->mObj, &p, true, B(g), g.length(), r, NULL)); }
    bool ParseChild(ConfigParser& p, ConfigObject* c, bool a = true, bool r = true)
    { return Ret(ee_won_cfgo_parse_child(this->mObj, &p, c, a, r, NULL)); }
    void RegisterKeyValue(const char* k, EeWonCfgVal* v) { ee_won_cfgo_register_key_value(this->mObj, (const uint8_t*)k, strlen(k), v); }

    std::string mName;                      // +0x18
    std::string mBaseName;                  // +0x28
    ConfigObject* GetParentObject() { return this->mParent; }
    ConfigObject* mParent;                           // +0x38
    EeWonCfgObject* mObj;
private:
    static void Assign(void* c, const uint8_t* b, size_t n) { static_cast<std::string*>(c)->assign((const char*)b, n); }
    ConfigObject(const ConfigObject&);
    ConfigObject& operator=(const ConfigObject&);
};
}
#endif
