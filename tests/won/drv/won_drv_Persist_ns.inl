// the functions only the drivers use, cut from ee/wonapi/WONLobbyPersistence.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// (R6 WON round 55: more of them, and the option flags' macro)
inline GUIString LobbyGetUserNameAt(size_t inPos) { return LobbyPCText(LobbyPC_::UserNameAt, (int64_t)inPos); }
inline GUIString LobbyUserText(const LobbyUserInfo* inUser, int inWhich)
{ size_t n = 0; const uint32_t* u = ee_won_persist_user_text(inUser, inWhich, &n); return LobbyPersistString(u, n); }
inline void LobbySetTabSelect(const GUIString& inTab) { LobbyPC1(LobbyPC_::ChangeTabSelect, inTab); }
inline LobbyFriend* LobbyFindFriend(unsigned long inId) { return (LobbyFriend*)LobbyPC(LobbyPC_::FindFriend, (int64_t)inId); }
inline bool LobbyIsNameIgnored(const GUIString& inName) { return LobbyPC1(LobbyPC_::IsIgnored, inName) != 0; }
// the blocked CD key ids (loaded and saved, never filled by the lobby)
inline bool LobbyIsCDKeyBlocked(unsigned long inId) { return LobbyPC(LobbyPC_::IsCDKeyBlocked, (int64_t)inId) != 0; }
inline GUIString LobbyGetLanNameAt(size_t inPos) { return LobbyPCText(LobbyPC_::LanNameAt, (int64_t)inPos); }
inline void LobbySetLanName(const GUIString& inName) { LobbyPC1(LobbyPC_::SetLanName, inName); }
// a server's reconnect id (0 when none); setting one stamps the time and saves the user's file
inline int LobbyGetReconnectId(const IPAddr& inAddr) { return (int)LobbyPC(LobbyPC_::ReconnectId, LobbyPersistAddr(inAddr)); }
inline void LobbySetReconnectId(const IPAddr& inAddr, int inId) { LobbyPC(LobbyPC_::SetReconnectId, LobbyPersistAddr(inAddr), inId); }
// the game list's filters: a column's values (unique, in the order added), the defaults the config adds
inline size_t LobbyGetFilterCount(const GUIString& inColumn) { return (size_t)LobbyPC1(LobbyPC_::FilterCount, inColumn); }
inline GUIString LobbyGetFilterValueAt(const GUIString& inColumn, size_t inPos)
{ return LobbyPCText(LobbyPC_::FilterValueAt, (int64_t)inPos, &inColumn); }
// comma-separated values into a default filter; a column with values is skipped unless appending
inline void LobbyAddGameOption(const GUIString& inColumn, const GUIString& inValues, bool inAppend)
{ LobbyPC2(LobbyPC_::AddGameOption, inColumn, inValues, inAppend); }
// the options (defaults without lobby data); a setter marks the settings changed only on a change, the sound and
// music ones set the global dirty flag to whether they differ from the saved state
#define EE_LOBBY_PERSIST_FLAG(Name, F) \
    inline bool LobbyGet##Name() { return LobbyPC(LobbyPC_::Flag, (int64_t)EeWonPrefsFlag::F) != 0; } \
    inline void LobbySet##Name(bool inOn) { LobbyPC(LobbyPC_::ChangeFlag, (int64_t)EeWonPrefsFlag::F, inOn); }
EE_LOBBY_PERSIST_FLAG(FilterDirtyWords, FilterDirtyWords)
EE_LOBBY_PERSIST_FLAG(DoAutoAFK, DoAutoAfk)
EE_LOBBY_PERSIST_FLAG(ChatSoundEffects, ChatSoundEffects)
EE_LOBBY_PERSIST_FLAG(StagingSoundEffects, StagingSoundEffects)
EE_LOBBY_PERSIST_FLAG(ShowConfirmations, ShowConfirmations)
EE_LOBBY_PERSIST_FLAG(AutoPingGames, AutoPingGames)
EE_LOBBY_PERSIST_FLAG(ShowGamesInProgress, ShowGamesInProgress)
EE_LOBBY_PERSIST_FLAG(AnonymousToFriends, AnonymousToFriends)
inline void LobbySetCrossPromotion(bool inOn) { LobbyPC(LobbyPC_::ChangeFlag, (int64_t)EeWonPrefsFlag::CrossPromotion, inOn); }
inline void LobbySetLobbySoundEffects(bool inOn) { LobbyPC(LobbyPC_::ChangeFlag, (int64_t)EeWonPrefsFlag::LobbySoundEffects, inOn); }
inline void LobbySetLobbyMusic(bool inOn) { LobbyPC(LobbyPC_::ChangeFlag, (int64_t)EeWonPrefsFlag::LobbyMusic, inOn); }
#undef EE_LOBBY_PERSIST_FLAG
// the saved login users, by name ignoring case (none without lobby data)
inline size_t LobbyGetUserCount() { return (size_t)LobbyPC(LobbyPC_::UserCount); }
inline long LobbyGetUserLastUseAt(size_t inPos) { return (long)LobbyPC(LobbyPC_::UserLastUseAt, (int64_t)inPos); }
inline LobbyUserInfo* LobbyGetCurrentUser() { return (LobbyUserInfo*)LobbyPC(LobbyPC_::CurrentUser); } // NULL: the LAN user, or no record
inline void LobbySetConnectionSpeed(unsigned short inSpeed) { LobbyPC(LobbyPC_::ChangeConnectionSpeed, inSpeed); }
inline void LobbyRestoreDefaults() { LobbyPC(LobbyPC_::RestoreDefaults); } // the user flag set, the global one on a change
// the friends, by user id (not owned)
inline size_t LobbyGetFriendCount() { return (size_t)LobbyPC(LobbyPC_::FriendCount); }
inline LobbyFriend* LobbyGetFriendAt(size_t inPos) { return (LobbyFriend*)LobbyPC(LobbyPC_::FriendAt, (int64_t)inPos); }
inline void LobbyRemoveFriend(unsigned long inId) { LobbyPC(LobbyPC_::RemoveFriend, (int64_t)inId); } // the user flag: whether one went
// the ignored names, ignoring case; the user flag set to whether the list changed
inline size_t LobbyGetIgnoredNameCount() { return (size_t)LobbyPC(LobbyPC_::IgnoredCount); }
inline size_t LobbyGetLanNameCount() { return (size_t)LobbyPC(LobbyPC_::LanNameCount); }
inline void LobbyRemoveLanName() { LobbyPC(LobbyPC_::RemoveLanName); } // the most recent other one becomes current
// the direct-connect addresses and their names, by address
inline size_t LobbyGetDirectConnectCount() { return (size_t)LobbyPC(LobbyPC_::DirectCount); }
inline void LobbyResetFilters() { LobbyPC(LobbyPC_::ResetFilters); } // the defaults copied, the user flag set
inline LobbyUserInfo* LobbyFindUser(const GUIString& inName) { return (LobbyUserInfo*)LobbyPC1(LobbyPC_::FindUser, inName); }
// records a login as a saved user's most recent use (a new user gets a free id, its stale file deleted); with
// inExistingOnly NULL for a user never seen before
inline LobbyUserInfo* LobbyAddUser(const GUIString& inName, const GUIString& inPassword, bool inExistingOnly)
{ return (LobbyUserInfo*)LobbyPC2(LobbyPC_::AddUser, inName, inPassword, inExistingOnly); }
inline GUIString LobbyGetUserPassword(const GUIString& inName)
{ LobbyUserInfo* u = LobbyFindUser(inName); return u != NULL ? LobbyUserText(u, 1) : GUIString(); }
inline GUIString LobbyGetIgnoredNameAt(size_t inPos) { return LobbyPCText(LobbyPC_::IgnoredAt, (int64_t)inPos); }
inline void LobbyAddDirectConnect(const IPAddr& inAddr, const GUIString& inName)
{ LobbyPC1(LobbyPC_::AddDirect, inName, LobbyPersistAddr(inAddr)); }
inline void LobbyAddFilterValue(const GUIString& inColumn, const GUIString& inValue) { LobbyPC2(LobbyPC_::AddFilterValue, inColumn, inValue); }
// (an emptied column stays)
inline void LobbyRemoveFilterValue(const GUIString& inColumn, const GUIString& inValue) { LobbyPC2(LobbyPC_::RemoveFilterValue, inColumn, inValue); }
inline unsigned short LobbyGetConnectionSpeed() { return (unsigned short)LobbyPC(LobbyPC_::ConnectionSpeed); } // 50
