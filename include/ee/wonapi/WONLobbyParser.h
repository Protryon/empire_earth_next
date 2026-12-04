// WONLobby command parser: Rust-made RcBoxed record (R6 WON round 56: chatobj.rs).
#ifndef EE_WONAPI_WONLOBBYPARSER_H
#define EE_WONAPI_WONLOBBYPARSER_H
#include "ee/wonapi/WONDriver.h" // EE_WON_DRV
#include "rust/won_lobby/chatobj.h"
#include "rust/won_net/ffi_parse.h"
#include "ee/wonapi/WONLobbyGUI.h"
#include "rust/won_net/chat.h"
namespace WONAPI {
#include EE_WON_DRV(Parser_StringParserClass)
#ifdef EE_WON_DRIVER
#include "won_frozen_ChatParser.h"
#else
class ChatCommandParser : public RefCount {
public:
    ChatCommandParser() = delete;
    EeWonChatParser* mParser;
};
#endif
}
#endif
