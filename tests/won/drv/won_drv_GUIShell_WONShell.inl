// the members only the drivers use, cut from ee/wonapi/WONGUIShell.h's WONShell (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    static intptr_t Op(Component* c, EeWonShellOp op, intptr_t a = 0, intptr_t b = 0)
    {
        EeWonShell* s = Of(c);
        return s ? ee_won_shell_op(s, op, a, b) : 0;
    }
