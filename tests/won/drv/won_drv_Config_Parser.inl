// ConfigParser, cut from ee/wonapi/WONLobbyConfig.h (R6 WON round 54: the game calls the Rust parser directly):
// included at namespace scope when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// A config file parser. The parser is ee_won's object whole (rust/crates/ee_won_net/src/cfgparser.rs: the reader,
// the pushback and define scopes, the parent, the texts, the flags; ConfigParser.cpp and ConfigToken.cpp are
// deleted): these are the inline forwards the game calls, which throw the reader's failures as the original did. The
// rest (the token reads, the saved position, the define scopes, ...) only the drivers call: R6 WON lobby and network
// round 38 moved them to tests/won/won_cfgparser_methods.inl (won_cfgparser_driver.h). R6 WON lobby and network
// round 46: the class is a view, `this` the Rust parser (New and Free make and free one), so cfgobject.rs makes its
// include parsers itself.
class ConfigParser {
private:
    ConfigParser();
    ~ConfigParser();
    ConfigParser(const ConfigParser&);
    ConfigParser& operator=(const ConfigParser&);
    static void Take(void* c, const uint8_t* b, size_t n) { static_cast<std::string*>(c)->assign((const char*)b, n); }
    static const uint8_t* B(const std::string& s) { return (const uint8_t*)s.data(); }
public:
    EeWonCfgParser* Obj() const { return reinterpret_cast<EeWonCfgParser*>(const_cast<ConfigParser*>(this)); } // the Rust parser
    static ConfigParser* New() { return reinterpret_cast<ConfigParser*>(ee_won_cfgp_new()); }
    static void Free(ConfigParser* p) { ee_won_cfgp_free(p->Obj()); }
    // the process-wide line count (0x966b54) is ee_won's (rust/crates/ee_won_net/src/config.rs)
    static void ResetLineCount() { ee_won_config_reset_line_count(); }
    static int GetLineCount() { return ee_won_config_line_count(); }
    void SetError(const std::string& e, bool a) { ee_won_cfgp_set_error(this->Obj(), B(e), e.length(), a); }
    void AddWarning(const std::string& w) { ee_won_cfgp_add_warning(this->Obj(), B(w), w.length()); }
    std::string GetAbortReason() { std::string s; ee_won_cfgp_abort_reason(this->Obj(), Take, &s); return s; }
    void SetWarningsAsErrors(bool on) { ee_won_cfgp_set_field(this->Obj(), EeWonCfgpField::WarningsAsErrors, on); }
    bool OpenFile(const std::string& p)
    { int32_t s = 0; bool r = ee_won_cfgp_open_file(this->Obj(), B(p), p.length(), &s); FileReaderCheck(s); return r; }
    void CloseFile() { ee_won_cfgp_close_file(this->Obj()); }
    bool AddDefine(const std::string& n, const std::string& v, bool r)
    { return ee_won_cfgp_add_define(this->Obj(), B(n), n.length(), B(v), v.length(), r); }
#ifdef EE_WON_CFGPARSER_DRIVER
#include "won_cfgparser_methods.inl" // the methods only the drivers call (tests/won)
#endif
};
