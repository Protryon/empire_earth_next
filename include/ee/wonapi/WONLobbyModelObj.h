// The lobby model's player, client, client list, game, friend, group, server and lists: Rust-made RcBoxedExtra
// records (R6 WON round 56: modelobj.rs, rckind.rs BoxedExtra). Drivers keep the C++ shells under EE_WON_DRIVER.
#ifndef EE_WONAPI_WONLOBBYMODELOBJ_H
#define EE_WONAPI_WONLOBBYMODELOBJ_H
#include "rust/won_lobby/records.h"
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_lobby/modelobj.h"
#include "rust/won_lobby/modelbuf.h"
#include "rust/won_net/ipobj.h"

typedef EeWonModelField LobbyMF;
typedef EeWonModelCall LobbyMC;

#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyModelObj.h"
#else
// View of a Rust-made model shell (`RcBoxedExtra`: mModel at +16, mExtra at +24: mEE for LobbyGame, mSocket for LobbyLanClient).
class LobbyModelObject : public RefCount {
public:
    LobbyModelObject() = delete;
    intptr_t MGet(LobbyMF inField) const { return ee_won_model_get(this->mModel, inField); }
    void MSet(LobbyMF inField, intptr_t inValue) { ee_won_model_set(this->mModel, inField, inValue); }
    intptr_t M(LobbyMC inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) const
    { return ee_won_model_call(this->mModel, inCall, a, b, c, (intptr_t)GetEmptyGUIStringData()); }
    GUIString MText(LobbyMF inField) const { return GUIString((GUIStringData*)this->MGet(inField)); }
    void MSetText(LobbyMF inField, const GUIString& inText) { this->MSet(inField, (intptr_t)inText.mData.get()); }
    IPAddr MAddr(LobbyMF inField) const { return IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)this->MGet(inField))); }
    void MSetAddr(LobbyMF inField, const IPAddr& inAddr) { this->MSet(inField, (intptr_t)inAddr.GetValue()); }
    intptr_t MBuf(EeWonModelBufCall inCall, intptr_t a = 0, intptr_t b = 0, intptr_t c = 0) const
    { return ee_won_modelbuf_game_call(const_cast<LobbyModelObject*>(this), inCall, a, b, c); }
    // EETestFixture.cpp's reads on LobbyGame / LobbyClientList / LobbyClient
    bool GetIsHost() const { return this->MGet(LobbyMF::GameIsHost) != 0; }
    SmartPtr<LobbyModelObject> GetClients() const { return SmartPtr<LobbyModelObject>((LobbyModelObject*)this->MGet(LobbyMF::GameClients)); }
    size_t GetCount() const { return (size_t)this->M(LobbyMC::ListCount); }
    bool AreAllReady() { return this->M(LobbyMC::GameAllReady) != 0; }
    bool IsReady() { return this->M(LobbyMC::ClientIsReady) != 0; }
    GUIString GetName() const { return this->MText(LobbyMF::GameName); }
    EeWonModel* mModel; // +16 (SHELL_MODEL)
    void* mExtra;       // +24 (shell_ee for LobbyGame, mSocket for LobbyLanClient)
};
static_assert(offsetof(LobbyModelObject, mModel) == 2 * sizeof(void*) && offsetof(LobbyModelObject, mExtra) == 3 * sizeof(void*),
              "modelobj.rs SHELL_MODEL / shell_ee / RcBoxedExtra");
typedef LobbyModelObject LobbyPlayer;
typedef LobbyModelObject LobbyClient;
typedef LobbyModelObject LobbyLanClient;
typedef LobbyModelObject LobbyClientList;
typedef LobbyModelObject LobbyGame;
typedef LobbyModelObject LobbyFriend;
typedef LobbyModelObject LobbyGroup;
typedef LobbyModelObject LobbyServer;
typedef LobbyModelObject LobbyServerList;
typedef LobbyModelObject LobbyGameList;
#endif
#endif
