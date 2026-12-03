// C:\EEX\Empire Earth\Scenario Editor\EESELoadThread.h (RECONSTRUCTION; file name inferred). The
// scenario editor's loading thread (not polymorphic; EESELoadThread.cpp 0x172125..0x172b0f, __FILE__ 0x4c2f70). The
// member names mThread/mThreadCreated/mThreadDone/mMessageQueueDone, the parameter inThreadPriority and
// EESELoadThread::Main come from the ctor's ESVERIFY texts; everything else is named by offset (provisional name).
// The editor holds it at EEUIFScenarioEditor +0x200. Posted messages 0x401..0x40c go to HandleMessage (0x17285c).
// Requires lle/TSScheduler.h (the threads, the events) (its EESEAChangeLoadText: ee/EEARust.h). The posts
// are inline (one TSThread::Post each): out of line, the game's actions named the editor's load thread for three of
// them (tools/cpp_deps.py; PORT_LEARNINGS "Cycle cuts, round 3").
#ifndef EE_EESELOADTHREAD_H
#define EE_EESELOADTHREAD_H
#include "rust/game/screens.h"

class EESEAChangeLoadText;
class EEUIFScenarioEditor;

// The load thread is a Rust record, made and freed in Rust (ee_game screens editor_selt_direct.rs
// EeScreensSeLoadThread: UI round 14; its statements and the tabs' posts are there too); this is its C++ view.
class EESELoadThread {
public:
    EESELoadThread() = delete;
    // the posts C++ still makes (one TSThread::Post each; provisional names by message number)
    // a player's tech tree to reload
    void Post403(void* inParameter, bool inFlag) { this->mThread->Post(0x403, inParameter, (void*)inFlag, true); }
    // a player's epoch media to load
    void Post406(void* inParameter1, void* inParameter2) { this->mThread->Post(0x406, inParameter1, inParameter2, true); }
    // a player's start epoch to apply (ICF-folded into 0x11aa6c, EEAResetAllPlayerInfo, with RTSGraphics::PostSetRasterizer)
    void Post407(void* inParameter1, void* inParameter2) { this->mThread->Post(0x407, inParameter1, inParameter2, true); }

    EEUIFScenarioEditor* mEditor;           // +0x00 (the ctor's first argument: the editor; Handle402 reads its mTabGroups[3], mouse location)
    TSThread* mThread;                      // +0x04
    TSEvent* mThreadCreated;                // +0x08
    TSEvent* mThreadDone;                   // +0x0c
    TSEvent* mMessageQueueDone;             // +0x10
    EESEAChangeLoadText* mChangeLoadText;   // +0x14 (new in the ctor; dereferenced by the dtor)
    bool mIsDone;                           // +0x18 the quit flag (Main loops until it is set)
};
static_assert(sizeof(EESELoadThread) == sizeof(EeScreensSeLoadThread) &&
                  offsetof(EESELoadThread, mThread) == offsetof(EeScreensSeLoadThread, mThread) &&
                  offsetof(EESELoadThread, mMessageQueueDone) == offsetof(EeScreensSeLoadThread, mMessageQueueDone) &&
                  offsetof(EESELoadThread, mChangeLoadText) == offsetof(EeScreensSeLoadThread, mChangeLoadText) &&
                  offsetof(EESELoadThread, mIsDone) == offsetof(EeScreensSeLoadThread, mIsDone),
              "editor_selt_direct.rs EeScreensSeLoadThread");

#endif
