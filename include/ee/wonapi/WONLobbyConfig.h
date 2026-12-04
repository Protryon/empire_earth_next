// WONLobby configuration: WONAPI's config file parser and registry key, and the lobby's private state
#ifndef EE_WONAPI_WONLOBBYCONFIG_H
#define EE_WONAPI_WONLOBBYCONFIG_H
#include "rust/won_net/config.h"
#include "rust/won_net/cfgparser.h"
#include "rust/won_net/regkey.h"
#include "ee/wonapi/WONDriver.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "ee/wonapi/WONLobbyParser.h"
#include "ee/wonapi/WONLobbyPersistence.h"
#include "ee/wonapi/WONLobbyLogic.h"
namespace WONAPI {

// A config file parser: ee_won's object whole (rust/crates/ee_won_net/src/cfgparser.rs); the game hands its
// EeWonCfgParser* around as this opaque type and calls the Rust parser directly (R6 WON round 54); the class of
// forwards is the drivers'
class ConfigParser;
#include EE_WON_DRV(Config_Parser)

// a registry key (RTTI RegKey, three virtual slots): the port keeps no registry; a key is a block of config.yaml
// (ee_won regkey.rs EeWonRegKey). R6 WON lobby and network round 37: the game makes its one key's calls on the Rust
// key (LobbyConfig.cpp); the C++ class over it is the drivers' (tests/won/won_regkey.h).

class LobbyPersistentData;
class LobbyContainer;
class WindowEventBase;
class ChatCommandParser;
// the lobby's private state (0x118 bytes; constructor 0x7628c0, destructor 0x7630a0; created by 0x761fb0).
// This revision has no BigFileList after mInitError (later SDKs add one). R6 WON lobby and network round 38: the
// plain members (the version status, the terms-of-use times, the product ids, the lobby port, the firewall flags,
// the public address) are lobbyprv.rs's (EeWonLobbyPrvField); the never-read mLastTimerTick is gone.
class WONLobbyPrv : public RefCount {
public:
    WONLobbyPrv();
    virtual ~WONLobbyPrv(); // 0x7630a0 (scalar deleting destructor 0x763080)
    bool Init(ResourceConfigTable*,void (*)(ComponentConfig*));
    void InitAuth(const std::wstring&,const char* = NULL);
    void Destroy();
    SmartPtr<LobbyPersistentData> mPersistentData; // 0x08
    SmartPtr<LobbyConfig> mConfig; // 0x0c
    SmartPtr<LobbyContainer> mLobbyContainer; // 0x10
    GUIString mInitError; // 0x14
    SmartPtr<RustLogic> mAccountLogic; // 0x18
    SmartPtr<RustLogic> mDialogLogic; // 0x1c
    SmartPtr<RustLogic> mInitLogic; // 0x20
    SmartPtr<RustLogic> mRoutingLogic; // 0x24
    SmartPtr<RustLogic> mStagingLogic; // 0x28
    SmartPtr<RustLogic> mLanLogic; // 0x2c
    SmartPtr<RustLogic> mPingLogic; // 0x30 (a RustLogic of the Ping kind since R6 WON round 39)
    EeWonLogicMgr* mLogicMgr; // 0x34..0x40 (logicmgr.rs, owned)
    SmartPtr<RefCount> mUDPManager; // 0x40 (a Rust-made UDPManager: netmade.rs)
    SmartPtr<WindowEventBase> mTimerEvent; // 0x44
    // (mLobbyStatus +0x4c, mRunMode +0x50 and mSuspended +0x54 are lobbyprv.rs's since R6 WON lobby/net round 40)
    SmartPtr<ServerContext> mAccountServers; // 0x58
    SmartPtr<ServerContext> mAuthServers; // 0x5c
    SmartPtr<ServerContext> mDirServers; // 0x60
    SmartPtr<ServerContext> mRoomDirServers; // 0x64
    SmartPtr<ServerContext> mFirewallDetectServers; // 0x68
    SmartPtr<ServerContext> mPatchServers; // 0x6c
    SmartPtr<AuthContext> mAuthContext; // 0x74
    CDKey mCDKey; // 0x78..0x94 (0x1c bytes)
    std::wstring mLoginCommunity; // 0x94..0xa4
    // (mHasSetHashFileList +0xa4 and mHashFileList +0xa8 are lobbyprv.rs's since R6 WON round 39)
    std::string mSysTOUPath,mGameTOUPath; // 0xc8, 0xd8
    SmartPtr<ChatCommandParser> mChatCommandParser; // 0x110
    LobbyGameType mCurGameType; // 0x114..0x118
};
extern SmartPtr<WONLobbyPrv> gLobbyData;     // 0x96630c (an intrusive SmartPtr)
// LobbyConfig::mDefaultFileName is 0x966310; declared in WONLobbyGUI.h.

#include EE_WON_DRV(Config_HostFn) // ConfigObject's host (the drivers'; the game's is cfgobject.rs game_host, R6 WON round 55)
}
#endif
