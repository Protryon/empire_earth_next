// TEST ONLY: minimal C++ anchor for the in-process UI fixture and EE-SIM editor alignment map.
#include <stdint.h>
#include <map>
#include "rust/game/fixture.h"
#include "rust/game/sim_driver.h"

static int64_t EEFixtureNoop(EeFixtureCall*) { return 0; }
static void EETestFixtureConfigure() { ee_fixture_configure(EEFixtureNoop); }
extern void (*gEETestFixtureConfigure)();
static const bool sEETestFixtureRegistered = (gEETestFixtureConfigure = EETestFixtureConfigure, true);

#if defined(_MSC_VER)
#pragma comment(linker, "/include:EETestCommsRefresh")
#pragma comment(linker, "/include:gEETestComms")
#endif

extern std::map<const void*, unsigned long> gSeetAlignments;

extern "C" int64_t ee_simcpp_sed(EeSimDriverSed inOp, uintptr_t p, const int64_t*, const float*, const char*)
{
    if (inOp == EeSimDriverSed::AlignmentHas) return gSeetAlignments.count((const void*)p);
    if (inOp == EeSimDriverSed::AlignmentGet) return gSeetAlignments[(const void*)p];
    return 0;
}
