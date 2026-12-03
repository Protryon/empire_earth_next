// the members only the drivers use, cut from ee/wonapi/WONAPICore.h's WONAPICore (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    static void AddToSocketThread(SocketOp* op) { ee_won_api_socket_op(static_cast<void*>(op),true); } //2f2ef0
