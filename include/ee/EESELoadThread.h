// EESELoadThread.h
#ifndef EE_EESELOADTHREAD_H
#define EE_EESELOADTHREAD_H
#include "rust/game/screens.h"
class EESEAChangeLoadText;
class EEUIFScenarioEditor;
class EESELoadThread {
public:
    EESELoadThread() = delete;
    void Post403(void* inParameter, bool inFlag) { this->mThread->Post(0x403, inParameter, (void*)inFlag, true); }
    void Post406(void* inParameter1, void* inParameter2) { this->mThread->Post(0x406, inParameter1, inParameter2, true); }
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
