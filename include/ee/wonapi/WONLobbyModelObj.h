// Rust-made lobby model views for the game build (full shells frozen in tests/won/drv/won_frozen_LobbyModelObj.h).
#ifndef EE_WONAPI_WONLOBBYMODELOBJ_H
#define EE_WONAPI_WONLOBBYMODELOBJ_H
#include "rust/won_lobby/records.h"
#include "ee/wonapi/WONDriver.h"
#include "rust/won_lobby/modelobj.h"
#include "rust/won_net/ipobj.h"
typedef EeWonModelField LobbyMF;
typedef EeWonModelCall LobbyMC;
#ifdef EE_WON_DRIVER
#include "won_frozen_LobbyModelObj.h"
#else
class LobbyModelObject : public RefCount {
public:
    LobbyModelObject() = delete;
    intptr_t MGet(LobbyMF f) const { return ee_won_model_get(this->mModel, f); }
    intptr_t M(LobbyMC c) const { return ee_won_model_call(this->mModel, c, 0, 0, 0, (intptr_t)GetEmptyGUIStringData()); }
    IPAddr MAddr(LobbyMF f) const { return IPAddr::FromValue(ee_won_ipaddr_clone((const EeWonIpAddr*)this->MGet(f))); }
    bool GetIsHost() const { return this->MGet(LobbyMF::GameIsHost) != 0; }
    SmartPtr<LobbyModelObject> GetClients() const { return SmartPtr<LobbyModelObject>((LobbyModelObject*)this->MGet(LobbyMF::GameClients)); }
    size_t GetCount() const { return (size_t)this->M(LobbyMC::ListCount); }
    bool AreAllReady() { return this->M(LobbyMC::GameAllReady) != 0; }
    bool IsReady() { return this->M(LobbyMC::ClientIsReady) != 0; }
    GUIString GetName() const { return GUIString((GUIStringData*)this->MGet(LobbyMF::GameName)); }
    EeWonModel* mModel;
    void* mExtra;
};
static_assert(offsetof(LobbyModelObject, mModel) == 2 * sizeof(void*) && offsetof(LobbyModelObject, mExtra) == 3 * sizeof(void*),
              "modelobj.rs SHELL_MODEL / shell_ee / RcBoxedExtra");
typedef LobbyModelObject LobbyClient;
typedef LobbyModelObject LobbyClientList;
typedef LobbyModelObject LobbyGame;
#endif
#endif
