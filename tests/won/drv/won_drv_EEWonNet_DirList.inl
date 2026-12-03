// the members only the drivers use, cut from ee/EEWonNet.h's DirList (R6 WON round 54): included in its class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
    void Keep(const DirList& inFrom, size_t inIndex) { ee_won_dirlist_keep(this->mList, inFrom.mList, inIndex); } // push_back
    bool empty() const { return this->size() == 0; }
    void clear() { ee_won_dirlist_clear(this->mList); }
    EeWonDirList* get() const { return this->mList; }
