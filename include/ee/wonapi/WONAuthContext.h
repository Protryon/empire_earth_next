// AuthContext view for the game build (full header frozen in tests/won/drv/won_frozen_AuthContext.h).
#ifndef EE_WONAPI_WONAUTHCONTEXT_H
#define EE_WONAPI_WONAUTHCONTEXT_H
#include "ee/wonapi/WONDriver.h"
#include "rust/won_net/authlogin.h"
#include "rust/won_net/authobj.h"
#ifdef EE_WON_DRIVER
#include "rust/won_net/cdkeystore.h"
#endif
namespace WONAPI {
#ifdef EE_WON_DRIVER
#include "won_frozen_AuthContext.h"
#else
class AuthContext : public RefCount {
public:
    AuthContext() = delete;
    std::wstring GetName() const
    { std::wstring s; ee_won_auth_login_text_wide(ee_won_authctx_login(this->mCore), 1, sizeof(wchar_t), WonWideTextSink, &s); return s; }
private:
    const EeWonAuthCtx* mCore;
};
#endif
}
#endif
