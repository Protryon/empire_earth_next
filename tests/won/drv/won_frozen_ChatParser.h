// Frozen ChatCommandParser for tests/won drivers (R6 WON round 56: Rust-made RcBoxed in chatobj.rs).
class ChatCommandParser : public RefCount {
public:
    ChatCommandParser() : mParser(ee_won_chatparser_new()) {}
    virtual ~ChatCommandParser() { ee_won_chatparser_free(this->mParser); }
    void InitCommands() { ee_won_chatparser_init_commands(this->mParser); }
    void SetClientList(LobbyClientList* inClients, int inRoomFlags)
    { ee_won_chatparser_set_client_list(this->mParser, inClients, inRoomFlags); }
#include EE_WON_DRV(Parser_ChatCommandParser)
public:
    EeWonChatParser* mParser;
};
