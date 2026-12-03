// WONLobby command parser: original allocation 0x54, RTTI ChatCommandParser : RefCount.
// Names are provisional by behavior; field representations follow constructors, callers and EH cleanup.
#ifndef EE_WONAPI_WONLOBBYPARSER_H
#define EE_WONAPI_WONLOBBYPARSER_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_lobby/chatobj.h"
#include "rust/won_net/ffi_parse.h"   // ee_won_parser_format_* (chat.h no longer brings it)
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_net/chat.h"
#include "rust/won_net/ffi_parse.h"
namespace WONAPI {
#include EE_WON_DRV(Parser_StringParserClass) // StringParser (the drivers' scanner over ffi_parse.rs; the game's parsers are Rust's)
// ChatCommandParser (original allocation 0x54, vtable 0x851a9c; ChatCommandParser.cpp, 0x755750..0x757d67): the whole
// class is a Rust object since R6 WONLobby round 17 (rust/crates/ee_won_lobby/src/chatobj.rs EeWonChatParser: the
// command tables, the settings, what a parse leaves, the room's client list and the target client, InitCommands over
// the resource strings, the name look-ups and the help); these are the game's forwards (its reads are lobbytext.rs's,
// the drivers' forwards tests/won/drv/won_drv_Parser_ChatCommandParser.inl). Kept from the original: a
// one-character rest of line reads as empty, a name prefix shared by two clients is ambiguous, a duration needs a unit
// letter (D/H/M/S), and INFINITE keeps the previous duration.
class ChatCommandParser : public RefCount {
public:
    ChatCommandParser() : mParser(ee_won_chatparser_new()) {}
    virtual ~ChatCommandParser() { ee_won_chatparser_free(this->mParser); } // 0x3559f0; only virtual slot
    void InitCommands() { ee_won_chatparser_init_commands(this->mParser); }
    // the list held and the room flags (the help's)
    void SetClientList(LobbyClientList* inClients, int inRoomFlags)
    { ee_won_chatparser_set_client_list(this->mParser, inClients, inRoomFlags); }
#include EE_WON_DRV(Parser_ChatCommandParser) // the drivers' members (the commands, the parse and its results)
public:
    EeWonChatParser* mParser; // read in place by ee_won_lobby lobbytext.rs (ParserCommandText; R6 WON GUI round 40)
};
}
#endif
