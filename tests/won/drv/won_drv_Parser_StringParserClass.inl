// StringParser, cut from ee/wonapi/WONLobbyParser.h (R6 WON round 55: no game unit scans with one; the game's
// parsers are ee_won's): included at namespace scope when EE_WON_DRIVER is defined
// Real non-polymorphic scanner used by the original command/configuration parsers.
// Character accessors 0x2a48c0/0x2a4910 and EOF 0x2a4940 prove this representation. Every scan is ee_won's parser
// (ffi_parse.rs) over the text, its unit size and the cursor; the class is header-only since net round 27. The list
// reads and writes have no game caller (the hash file list is lobbyprv.rs's): R6 WON lobby
// and network round 38 moved them to tests/won/won_parser_lists.inl.
class StringParser {
public:
#include EE_WON_DRV(Parser_StringParser) // the drivers' members
    // a matched prefix is not rewound when input follows it
    StringParser() : mPos(0), mWide(false) { mNarrow=""; }
    void Set(const char* theStr) { mNarrow=theStr; this->mPos=0; this->mWide=false; }
    void Set(const wchar_t* theStr) { mWideText=theStr; this->mPos=0; this->mWide=true; }
    StringParser(const char* inText) { this->Set(inText); }
    StringParser(const wchar_t* inText) { this->Set(inText); }
    // a bare or quoted (escapes, L"...", "a"+"b") token, trailing whitespace trimmed; always true
    bool ReadString(std::wstring& outString, bool inStopAtWhitespace) //2a4ff0
    {
        outString.erase();
        ee_won_parser_read_wstring(this->Text(), this->Unit(), &this->mPos, inStopAtWhitespace, AppendUnits, &outString);
        return true;
    }
    // decimal or 0x hex with an optional '-'; true when the cursor moved (a lone '-' or '0x' too)
    // the SDK's 64-bit read accumulates in an int, as ReadValue(int&)
    // the sized reads store only on success (the original stored an uninitialised int after a failed read)
    // true/yes/on/y/t/1 or false/no/off/n/f/0; another word is consumed and leaves the value
    bool ReadString(std::string& outString, bool inStopAtWhitespace)
    {
        outString.erase();
        ee_won_parser_read_string(this->Text(), this->Unit(), &this->mPos, inStopAtWhitespace, AppendBytes, &outString);
        return true;
    }
    union { const char* mNarrow; const wchar_t* mWideText; };
    int mPos;
    bool mWide;
private:
    const void* Text() const { return this->mWide ? static_cast<const void*>(this->mWideText) : static_cast<const void*>(this->mNarrow); }
    uint32_t Unit() const { return this->mWide ? (uint32_t)sizeof(wchar_t) : 1u; }
    static void AppendBytes(void* inOut, const uint8_t* inBytes, size_t inLength)
    { static_cast<std::string*>(inOut)->append(reinterpret_cast<const char*>(inBytes), inLength); }
    static void AppendUnits(void* inOut, const uint32_t* inUnits, size_t inCount)
    { for (size_t i = 0; i < inCount; i++) *static_cast<std::wstring*>(inOut) += (wchar_t)inUnits[i]; }
#ifdef EE_WON_STRINGPARSER_DRIVER
#include "won_parser_lists.inl" // the list reads and writes only the drivers call (tests/won)
#endif
};

