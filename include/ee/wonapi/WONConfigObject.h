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
#ifdef EE_WON_DRIVER
#include "won_frozen_ConfigObject.h" // the drivers' class (its forwards, hooks, names and host: tests/won/drv)
#else
// a configuration object (0x54 bytes in the original). Its children, registered key values and key groups, its names,
// its hooks by class and every method are ee_won's object (rust/crates/ee_won_net/src/cfgobject.rs); the game's class
// is a view of its head (EeWonCfgHead: the parent and the Rust object; R6 WON round 55, a plain group Rust-made). An
// exception the Rust recorded waits in the WON exception channel (exc.rs) and is thrown again here (WonThrow).
class ConfigObject : public RefCount {
public:
    static void Sink(void* c, const uint8_t* b, size_t n) { static_cast<std::string*>(c)->append((const char*)b, n); }
    ConfigObject() : mParent(NULL), mObj(ee_won_cfgo_new_game(this)) {}
    virtual ~ConfigObject() { ee_won_cfgo_free(this->mObj); }
    bool ParseTopLevel(ConfigParser& p, const char* f)
    { int r = ee_won_cfgo_parse_top_level(this->mObj, &p, (const uint8_t*)f, f ? strlen(f) : 0, NULL); if (r < 0) WonThrow(); return r != 0; }
    ConfigObject* mParent;
    EeWonCfgObject* mObj;
};
static_assert(sizeof(ConfigObject) == 4 * sizeof(void*), "cfgobject.rs EeWonCfgHead: the RefCount, mParent, mObj");
#endif
}
#endif
