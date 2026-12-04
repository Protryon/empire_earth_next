// TEST ONLY: minimal C++ anchor for the in-process UI fixture.
#include <stdint.h>
#include "rust/game/fixture.h"

static int64_t EEFixtureNoop(EeFixtureCall*) { return 0; }
static void EETestFixtureConfigure() { ee_fixture_configure(EEFixtureNoop); }
extern void (*gEETestFixtureConfigure)();
static const bool sEETestFixtureRegistered = (gEETestFixtureConfigure = EETestFixtureConfigure, true);

#if defined(_MSC_VER)
#pragma comment(linker, "/include:EETestCommsRefresh")
#pragma comment(linker, "/include:gEETestComms")
#endif
