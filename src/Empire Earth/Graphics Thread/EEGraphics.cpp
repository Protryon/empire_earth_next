// Graphics Thread remaining C++ entry point (EEGraphics::Main for harness timeshim) and WON front host.
#include <windows.h>
#include "rust/game/rts.h"
#include "rust/won_lobby/wonfront.h"

#include "lle/LowLevelEngine.h"
#include "lle/NESynchronousServer.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEServer.h"
#include "ee/EEUserInterface.h"

extern NESynchronousCommunications* gCommunications;

// Win32 Sleep (not PlatSleep): tools/harness/timeshim.c caps frame rate by Sleep's caller return address inside EEGraphics::Main.
unsigned long EEGraphics::Main(void* inGraphics)
{
    ee_rts_graphics_start(inGraphics);
    while (ee_rts_graphics_pass(inGraphics))
#ifdef _WIN32
        Sleep(1);
#else
        PlatSleep(1);
#endif
    return 0;
}

extern "C" unsigned long ee_rtsgcpp_main(void* inGraphics) { return EEGraphics::Main(inGraphics); }

// ==== WON Front Host (EEWonFrontHost.inl kept intact) ===============================================================
#include "ee/EEWonFrontHost.inl"
static const bool sWonFrontHostSet = (ee_won_front_set_host(WonFrontHost), true);
