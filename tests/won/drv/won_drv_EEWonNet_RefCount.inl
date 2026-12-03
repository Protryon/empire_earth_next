// the members only the drivers use, cut from ee/EEWonNet.h's RefCount (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    unsigned long GetRefCount() const { return mRefCount; }
