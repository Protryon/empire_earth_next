// ee/wonapi/WONAuthContext.h: AuthContext is a Rust-made RcBoxed record (R6 WON round 56: authcpp.rs); CDKey is
// owned by gameprv.rs. Drivers keep both C++ classes under EE_WON_DRIVER.
#ifndef EE_WONAPI_WONAUTHCONTEXT_H
#define EE_WONAPI_WONAUTHCONTEXT_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "platform/PlatMessage.h"
#include "rust/won_net/authflow.h"
#include "rust/won_net/authlogin.h"
#include "rust/won_net/authobj.h"
#include "rust/won_net/cdkeystore.h"
namespace WONAPI {
inline const uint8_t* WonBytes(const std::string& inText) { return reinterpret_cast<const uint8_t*>(inText.data()); }
#ifdef EE_WON_DRIVER
#include "won_frozen_AuthContext.h"
#else
class AuthContext : public RefCount {
public:
    AuthContext() = delete;
    bool IsExpired(time_t inExtra = 0) { return ee_won_authctx_is_expired(this->mCore, (int64_t)inExtra); }
    void SetUserName(const std::wstring& inName) { this->LoginSet(EE_WON_AUTH_LOGIN_NAME, Utf16(inName)); }
    void SetPassword(const std::wstring& inPassword) { this->LoginSet(EE_WON_AUTH_LOGIN_PASSWORD, Utf16(inPassword)); }
    std::wstring GetName() const { return this->LoginText(1); }
    std::wstring GetPassword() const { return this->LoginText(2); }
    void SetDoAutoRefresh(bool inOn) { ee_won_authctx_set_do_auto_refresh(this->mCore, inOn); }
    const EeWonAuthCtx* Core() const { return this->mCore; }
private:
    const EeWonAuthCtx* mCore;
    static std::string Utf16(const std::wstring& inText) { std::string b; WideAppendUtf16LE(b, inText); return b; }
    std::wstring LoginText(int inWhich) const
    { std::wstring s; ee_won_auth_login_text_wide(ee_won_authctx_login(this->mCore), inWhich, sizeof(wchar_t), WonWideTextSink, &s); return s; }
    void LoginSet(int inWhich, const std::string& inValue)
    { ee_won_auth_login_set_wide(ee_won_authctx_login(this->mCore), inWhich, NULL, sizeof(wchar_t), 0, WonBytes(inValue), inValue.size(), 0); }
};
#endif
}
#endif
