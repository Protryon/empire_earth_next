// Frozen CDKey and AuthContext for tests/won drivers (R6 WON round 56: AuthContext is Rust-made in authcpp.rs,
// CDKey is owned by gameprv.rs). Included by WONAuthContext.h under EE_WON_DRIVER.
class CDKey {
protected:
    static constexpr const char* mCDKeyPath = "SOFTWARE\\Sierra\\CDKeys";
public:
    CDKey() : mKey(ee_won_cdkey_obj_new(NULL, 0)) {}
    CDKey(const std::string& inProduct) : mKey(ee_won_cdkey_obj_new(WonBytes(inProduct), inProduct.size())) {}
    CDKey(const CDKey& inKey) : mKey(ee_won_cdkey_obj_clone(inKey.mKey)) {}
    CDKey& operator=(const CDKey& inKey) { ee_won_cdkey_obj_assign(this->mKey, inKey.mKey); return *this; }
    ~CDKey() { ee_won_cdkey_obj_free(this->mKey); }
    bool LoadFromRegistry(long inMode = 2, const char* inKey = mCDKeyPath) { return this->Call(EeWonCdKeyCall::LoadRegistry, inKey, inMode); }
    #include EE_WON_DRV(Auth_CDKey)
    void Invalidate() { this->Call(EeWonCdKeyCall::Invalidate, NULL, 0); }
    void SetProductString(const std::string& inProduct) { this->Call(EeWonCdKeyCall::SetProduct, inProduct.data(), inProduct.size()); }
    bool Init(const std::string& inKey) { return this->Call(EeWonCdKeyCall::Init, inKey.data(), inKey.size()); }
    bool IsValid() const { return this->Call(EeWonCdKeyCall::IsValid, NULL, 0); }
    bool HasKey() const { return this->Call(EeWonCdKeyCall::HasKey, NULL, 0); }
    std::string KeyBytes() const { return this->Bytes(1); }
private:
    bool Call(EeWonCdKeyCall inCall, const void* inData, intptr_t inA) const { return ee_won_cdkey_obj_call(this->mKey, inCall, static_cast<const uint8_t*>(inData), inA); }
    std::string Bytes(int inWhich) const { std::string s; ee_won_cdkey_obj_bytes(this->mKey, inWhich, WonStringSink, &s); return s; }
    EeWonCdKeyObj* mKey;
};

class AuthContext : public RefCount {
    void Init();
    static void* NewCertOp(void* inContext);
protected:
    virtual ~AuthContext() { ee_won_authctx_free(this->mCore); }
public:
    AuthContext() { this->Init(); }
    #include EE_WON_DRV(Auth_AuthContext)
    void SetServerContext(ServerContext* inContext)
    { ee_won_authctx_set_server_context(this->mCore, inContext != NULL ? static_cast<RefCount*>(inContext) : NULL); }
    SmartPtr<ServerContext> GetServerContext()
    { return static_cast<ServerContext*>(static_cast<RefCount*>(ee_won_authctx_server_context_borrowed(this->mCore))); }
    bool IsExpired(time_t inExtra = 0) { return ee_won_authctx_is_expired(this->mCore, (int64_t)inExtra); }
    void SetUserName(const std::wstring& inName) { this->LoginSet(EE_WON_AUTH_LOGIN_NAME, std::wstring(), Utf16(inName)); }
    void SetPassword(const std::wstring& inPassword)
    { this->LoginSet(EE_WON_AUTH_LOGIN_PASSWORD, std::wstring(), Utf16(inPassword)); }
    std::wstring GetName() const { return this->LoginText(1); }
    std::wstring GetPassword() const { return this->LoginText(2); }
    void SetDoAutoRefresh(bool inOn) { ee_won_authctx_set_do_auto_refresh(this->mCore, inOn); }
    void SetCommunity(const std::wstring& inCommunity) { this->LoginSet(EE_WON_AUTH_LOGIN_SET_COMMUNITY, inCommunity); }
    void SetCDKey(const std::wstring& inCommunity, const CDKey& inKey)
    {
        this->LoginSet(EE_WON_AUTH_LOGIN_CDKEY, inCommunity, inKey.KeyBytes(), (inKey.HasKey() ? 1 : 0) | (inKey.IsValid() ? 2 : 0));
    }
    void Kill() { ee_won_authctx_kill(this->mCore); }
    const EeWonAuthCtx* Core() const { return this->mCore; }
private:
    const EeWonAuthCtx* mCore;
    static std::string Utf16(const std::wstring& inText) { std::string b; WideAppendUtf16LE(b, inText); return b; }
    std::wstring LoginText(int inWhich) const
    { std::wstring s; ee_won_auth_login_text_wide(ee_won_authctx_login(this->mCore), inWhich, sizeof(wchar_t), WonWideTextSink, &s); return s; }
    void LoginSet(int inWhich, const std::wstring& inKey, const std::string& inValue = std::string(), long long inNum = 0)
    {
        ee_won_auth_login_set_wide(ee_won_authctx_login(this->mCore), inWhich, inKey.data(), sizeof(wchar_t), inKey.size(),
                                   WonBytes(inValue), inValue.size(), inNum);
    }
};
