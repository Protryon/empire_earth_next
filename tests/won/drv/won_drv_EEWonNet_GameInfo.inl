// the drivers' part cut from ee/EEWonNet.h (R6 WON round 54): included there when EE_WON_DRIVER is defined (tools/xbuild.py build_won_test)
// The game room's published game information (provisional names): three strings and counts;
// implicit ctor/dtor out of line 0xcb3cf/0xcb3ea (EEServer's unit), implicit operator= 0xcd9ba (EEWonNet.cpp; it
// copies the word at +0x4c: sizeof 0x50, as EEWonNet.cpp's 0x50-byte locals). EEWonNet 0xcebbd/0xcece1 memcpy
// +0x48 (addressable) and clear it whole, the lobby's Start clears bit 0. A plain word, not a bitfield union: the
// implicit copy ctor 0x4d2258 copies it as one dword (a bitfield member adds xor/and bit merges).
// (the numbers, the original's +0x3c..+0x4c, are the record EeWonNetInfoFields, its base: rust/won_lobby/records.h)
struct EEWonNetGameInfo : EeWonNetInfoFields {
    UWideString mGameName;                  // +0x00
    UWideString mAddress;                   // +0x14
    UWideString mPassword;                  // +0x28

    // 0xcd9ba: the implicit member-wise copy (inline in the original; it returned nothing: no `mov eax, this`)
    EEWonNetGameInfo& operator=(const EEWonNetGameInfo& inInfo) = default;
};
