// SmartRoutingConnection's members only the drivers use, cut from ee/wonapi/WONRouting.h (R6 WON round 38): included in its
// class body when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// (each call below holds the socket's lock around the model's call, as the original's AutoCrit: ee_won_smart_locked)
void StartClientItr() { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::Start, 0, 0, 0, 0); }
// 2c3970: a chat command word (case-insensitive)
void AddCommandString(const std::wstring& inText, int inCommand) // an InputCommand
{ ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::AddCommand, (intptr_t)inText.data(), (intptr_t)inText.length(), inCommand, 0); }
void ClearCommandStrings() { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::ClearCommands, 0, 0, 0, 0); }
void SetAllowPartialNameMatch(bool inAllow) { this->SetSmart(EeWonSmartNumber::PartialNames, inAllow); } //2c40a0
void SetServerWideCommands(bool inOn) { this->SetSmart(EeWonSmartNumber::ServerWide, inOn); } //2c40f0
void SetDoColonEmote(bool inOn) { this->SetSmart(EeWonSmartNumber::ColonEmote, inOn); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (no game user left)
void SetSmart(EeWonSmartNumber inWhich, bool inOn) { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::Set, (intptr_t)inWhich, inOn, 0, 0); }
// cut from ee/wonapi/WONRouting.h in R6 WON lobby and network round 41 (the game's are wonnet.rs's, over the model)
void StartGroupItr() { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::Start, 1, 0, 0, 0); }
bool StartMemberItr(unsigned short inId) { return ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::Start, 2, inId, 0, 0) != 0; }
// 2c37d0: the client GetClient(id) finds ignored or not, the ignore list saved
void IgnoreClient(unsigned short inClientId, bool inOn) { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::Ignore, inClientId, inOn, 0, 0); }
// a line of chat input: a command, a colon emote or a broadcast; its request sent (ee_won routecpp.rs)
bool HandleInput(const std::wstring& inInput, int inGroupIdContext = -1)
{ return ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::HandleInput, (intptr_t) static_cast<RefCount*>(this), (intptr_t)inInput.data(), (intptr_t)inInput.length(), inGroupIdContext) != 0; }
// 2c2fc0, the ignore file's path (provisional name)
void SetProductName(const std::string& inPath) { ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::SetPath, (intptr_t)inPath.data(), (intptr_t)inPath.length(), 0, 0); }
unsigned short GetMyClientId() { return (unsigned short)ee_won_smart_locked(this->GetDataLock(), this->mModel, EeWonSmartLocked::ClientId, 0, 0, 0, 0); } // OnChat 0x4d040c
