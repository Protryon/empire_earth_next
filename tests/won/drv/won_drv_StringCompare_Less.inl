// the drivers' part cut from ee/wonapi/WONStringCompare.h (R6 WON round 54): included there when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
struct StringLessNoCase {
    bool operator()(const std::string& inLeft, const std::string& inRight) const
    { return StringCompareNoCase(inLeft, inRight) < 0; }
};
