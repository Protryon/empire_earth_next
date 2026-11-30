// C:\EEX\Empire Earth\Communications\EEServer.cpp (__FILE__ 0x4bb934): the game's lock-step server, 0xca90f..0xcd4f9
// (the WON error strings 0xcd4f9 open EEWonNet.cpp). Unit flags: the exe's module set.
// Game messages round 6: the server's and client's decisions (the connection handling, the boots and removals, the
// lobby's slots and players, the communications ticks' inputs, the votes, the laggers, the slot info, the migration's
// restart, the client's answers) are ee_netmsg session.rs over the host at the end of this file (EESessionHost: the
// world, lobby, UI and engine calls those members made); the members below forward to it. The golden:
// tests/net/ee_session_test.cpp (the original units, tests/net/orig_ee, over a stand-in world).
#include <windows.h>
#include "lle/LowLevelEngine.h"
#include "lle/NEMessage.h"
#include "lle/SESoundManager.h"
#include "lle/UIForm.h"
#include "lle/UIManager.h"
#include "lle/NESynchronousServer.h"
#include "lle/NESynchronousClient.h"
#include "ee/RTSWorld.h"
#include "ee/EEWorld.h"
#include "ee/EEPlayer.h"
#include "ee/EmpireEarth.h"
#include "ee/EEUserInterface.h"
#include "ee/EEMessage.h"
#include "ee/EEScenarioManager.h"
#include "ee/EESaveGameFiles.h"
#include "ee/EEDatabaseTables.h"
#include <mbstring.h>
#include "ee/EECommunications.h"
#include "ee/EEUIManager.h"
#include "ee/EEGamePreferences.h"
#include "ee/EEScreenEvent.h"
#include "ee/EEWonNet.h"
#include "rust/won_lobby/wonnet.h"
#include "ee/EEPSaveGameHeader.h"
#include "ee/EEARust.h"
#include "lle/UResourceFile.h"
#include "ee/EEClient.h"
#include "ee/EEGameSound.h"
#include "ee/EEPhysics.h"
#include "ee/EEServer.h"
#include "ee/EEUIFMainGame.h"
#include "ee/EEHumanPlayer.h"
#include <list>
#include <string>
#include "rust/sim/app.h"
#include "rust/sim/units.h"
#include "rust/game/gamecpp.h"
// (gDefaultPlayerColors, the 16 slots' default colours: gamecpp globals.rs)
void EELobbyPostConnectStatus(bool inConnected);   // 0x295ce3 (EELobbyInit.cpp; provisional name)
// ---- EEClient (ee/EEClient.h; EEClient.cpp's until WON lobby/net 43): its out-of-line members and its engine host
EEClient::EEClient() : NESynchronousClient(EEClient::Host) { ee_gamecpp_client_init(this); }
EEClient::~EEClient() { ee_gamecpp_client_drop(this); }
void EEClient::ExecuteRemovePlayer(unsigned char inPlayer, bool inWasBooted, bool inPlayerIsOOS, bool inGameIsExiting)
{ ee_gamecpp_session(this, false, EE_NETMSG_SESS_DO_REMOVE, inPlayer, inWasBooted, inPlayerIsOOS, inGameIsExiting, NULL, NULL); }
ptrdiff_t EEClient::Host(void* inClient, EeNetClOp inOp, size_t a, size_t b, size_t c, size_t d)
{
    EEClient* self = As<EEClient>(inClient);
    auto Session = [self](uint32_t inWhat, size_t inA) { return ee_gamecpp_session(self, false, inWhat, (int64_t)inA, 0, 0, 0, NULL, NULL); };
    switch (inOp) {
    case EeNetClOp::CreateXferFile: {   // the local file of an incoming transfer (NULL: a short name, an unknown extension, the file there)
        UWideString theName(reinterpret_cast<char*>(a));
        return (ptrdiff_t)ee_gamecpp_client_xfer_file(&theName, (unsigned long)b);
    }
    case EeNetClOp::IsPlaybackRecordingSession: return self->mIsMigrating;   // a server migration in progress
    case EeNetClOp::ConnectTimeout: return (ptrdiff_t)gNetworkAdapter;      // the global at 0x5308a0
    case EeNetClOp::ClientSlot: return self->mUISlotNumber;                 // 0xff until the server accepts it
    case EeNetClOp::IgnoreConnectionTimeout: return self->mIgnoreConnectionTimeout;   // set once booted
    // 0 could not connect (back to the game list), 1 connecting, 4 connecting with retries
    case EeNetClOp::SetConnectionState: Session(EE_NETMSG_SESS_DO_CONNECTION_STATE, (size_t)(long)(int32_t)a); return 0;
    case EeNetClOp::HandleMessage: Session(EE_NETMSG_SESS_DO_CLIENT_MESSAGE, a); return 0;
    case EeNetClOp::HandleUserInput: Session(EE_NETMSG_SESS_DO_LOCAL_INPUT, a); return 0;
    case EeNetClOp::HandleConnectionLost: Session(EE_NETMSG_SESS_DO_CONNECTION_LOST, 0); return 0;
    case EeNetClOp::HandleStartGame: Session(EE_NETMSG_SESS_DO_START_GAME, 0); return 0;
    case EeNetClOp::HandleStopGame: return 0;
    case EeNetClOp::HandleConnectionTimeoutWarning: ee_gamecpp_client_timeout_warning((unsigned long)a); return 0;
    case EeNetClOp::FsFree: delete reinterpret_cast<FSFile*>(a); return 0;
    default: return ee_lle_ne_client_host(inClient, inOp, a, b, c, d);   // the messages, the file: ee_game lle nemsg.rs
    }
}

// 0xb7992 (cdecl, was EEClient.cpp's): the DisplayMessage callback after the host left (the argument is not read)
static void EECancelGameCallback(void* inData) { gUserInterface->PostCancelGame(); }
static unsigned long sSample = 0xffffffff;   // 0x4bb8b8 (ExecuteRemovePlayer: the last booted/out-of-synch sound)

// Creates the game server with the lock-step rates from the game preferences, no vote or load running, and its locks
EEServer::EEServer(UWideString& inName, unsigned long inNetworkAdapter, unsigned long inCurrentCommunicationsTick, unsigned long inCurrentPhysicsTick, bool inAllowNewConnections,
                   bool inAnnounce)
    : NESynchronousServer(GameHost<EEServer>, GameMessageManagerHost<EEServer>, 16, 0x15e, 0x3c, gGamePreferences.mSettings.mMaxPTsPerSecond,
                          gGamePreferences.mSettings.mMinPTsPerSecond,
                          100.0f / gGamePreferences.mSettings.mPTRateTuningThreshold, gGamePreferences.mSettings.mMaxCTSendInterval,
                          gGamePreferences.mSettings.mCTSendIntervalStepUp, gGamePreferences.mSettings.mCTSendIntervalStepDown, inCurrentCommunicationsTick, inCurrentPhysicsTick, inName, inAllowNewConnections,
                          inAnnounce, inNetworkAdapter)
{
    ee_gamecpp_server_init(this);   // gamecpp session_objs.rs: the members, the fast selection, the three locks
}

// Destroys the server, stopping its threads and releasing its three locks
EEServer::~EEServer()
{
    ee_gamecpp_server_drop(this);
}

// ---- the members whose decisions are ee_netmsg session.rs's (EESession: the host's frame, then the Rust) ----

// A join request: refused for a wrong version or checksum, a closed game, a name in use or a full game; else a slot,
// the options and players sent and the saved game's or scenario's transfer started
void EEServer::ProcessConnectionRequest(unsigned char inSlot, const EEGameOptionsPlayer& inPlayer,
                                        const UWideString& inVersion, unsigned long inChecksum)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_CONNECTION_REQUEST, inSlot, (long long)inChecksum, 0, 0, &inPlayer, &inVersion);
}

// Removes a client: in a running game its player; the host leaving tells every client; in the lobby its slot reopened
void EEServer::BootPlayer(unsigned char inSlot, bool inWasBooted, bool inGameIsExiting)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_BOOT, inSlot, inWasBooted, inGameIsExiting, 0, NULL, NULL);
}

// A player's removal on the host: ours ends the game, another's is announced and removed
void EEServer::ExecuteRemovePlayer(unsigned char inPlayer, bool inWasBooted, bool inPlayerIsOOS, bool inGameIsExiting)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_REMOVE, inPlayer, inWasBooted, inPlayerIsOOS, inGameIsExiting, NULL, NULL);
}

// A system message on the host: ping answers, communications ticks, join requests, disconnections, reconnections
void EEServer::ProcessSystemMessage(NEMessage* inMessage)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_SYSTEM_MESSAGE, (long long)(uintptr_t)inMessage, 0, 0, 0, NULL, NULL);
}

// Filters a client message (whether to pass it on): votes, pause and join requests; the host removed turns client
bool EEServer::FilterPlayerInput(NEMessage* inMessage)
{
    return ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_FILTER, (long long)(uintptr_t)inMessage, 0, 0, 0, NULL, NULL) != 0;
}

// Stamps the host's local input with the fast-selection number; selection messages take a new one and run at once
void EEServer::PrepareLocalInput(NEMessage* inMessage)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_LOCAL_INPUT, (long long)(uintptr_t)inMessage, 0, 0, 0, NULL, NULL);
}

// A lobby message on the host: player info, transfer status, the game start, a joined player, slot info
void EEServer::HandleLobbyInput(NEMessage* inMessage)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_LOBBY_INPUT, (long long)(uintptr_t)inMessage, 0, 0, 0, NULL, NULL);
}

// Starts an edict vote (a running one closed with yes votes); true
bool EEServer::StartVote(unsigned short inEdict)
{
    return ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_START_VOTE, inEdict, 0, 0, 0, NULL, NULL) != 0;
}

// A slot's vote on the edict; once all have voted the result is broadcast
void EEServer::CastVote(unsigned char inIndex, bool inYes, unsigned char inCount)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_CAST_VOTE, inIndex, inYes, inCount, 0, NULL, NULL);
}

// Restarts the game as the new host: the humans' migration slots, the new host announced, the restart
void EEServer::HandleReconnectWaitTimedOut()
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_RECONNECT_TIMED_OUT, 0, 0, 0, 0, NULL, NULL);
}

// Broadcasts the lagging players: in multiplayer as a player bit mask (when it changed or forced), else the count
void EEServer::ReportLaggers(std::vector<unsigned char>& inSlots, bool inFlag)
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_LAGGERS, inSlots.empty() ? 0 : (long long)(uintptr_t)&inSlots[0], (long long)inSlots.size(), inFlag, 0, NULL, NULL);
}

// Sends every human player's network slot, address and firewall flag, when more than one human is left
void EEServer::SendPlayerSlotInfo()
{
    ee_gamecpp_session(this, true, EE_NETMSG_SESS_DO_SLOT_INFO, 0, 0, 0, 0, NULL, NULL);
}

// ---- the members that stay C++ ----

// New (LLE Network Engine round 6): the server's connection response: its error, the version, the send-to slot it
// names, the current tick, the lobby slot
NEMessage* EEServer::NewConnectionResponse(long inError, unsigned char inSendToSlot, unsigned char inUISlot)
{
    return new NEMRecord(kNetMessageClientConnectionRequestResponse,
                         {inError, inUISlot, inSendToSlot, this->GetCurrentCommunicationsTick()}, {gGameVersion});
}

// Removes a client from its lobby slot (removed-by-host response), forgets its slot and resends the slot's info
void EEServer::RefuseClient(EEGameOptionsPlayer& inPlayer)
{
    ee_gamecpp_server_refuse(this, &inPlayer);
}

// Returns the first world player index below the maximum that holds no player, else 0xff
unsigned char EEServer::GetFreePlayerSlot()
{
    return ee_gamecpp_server_free_player_slot(this);
}

// Returns true when the world has no teams
bool EEServer::ServerSlot28()
{
    return ee_app_teams_get(SIZE_MAX, NULL, 0) == 0;   // ee_sim app teams_ffi.rs
}

// Returns whether a server migration is in progress
bool EEServer::IsMigrating()
{
    return this->mIsMigrating;
}

// Returns a player's name in a static string (left unchanged when the player is not present)
const UWideString& EEServer::ServerSlot54(unsigned char inPlayer)
{
    static UWideString sName("");
    if (this->IsPlayerPresent(inPlayer))
        sName = gWorld.mPlayers[inPlayer]->mName;
    return sName;
}

// Returns a world player's network slot, 0xff when the player is not present
unsigned char EEServer::GetPlayerSendToSlot(unsigned char inPlayer)
{
    return this->IsPlayerPresent(inPlayer) ? gWorld.mPlayers[inPlayer]->mSlot : 0xff;
}

// Returns whether a world player index holds a player
bool EEServer::IsPlayerPresent(unsigned char inPlayer)
{
    return inPlayer < gWorld.mNumPlayers && gWorld.mPlayers[inPlayer] != NULL;
}

// Plays a warning sound: 1 out of sync, 2 resending
void EEServer::PlayWarningSound(long inSound)
{
    ee_gamecpp_server_warning_sound(inSound);
}

// Sends a file transfer's progress for the lobby slot of the given network slot
void EEServer::HandleXferStatus(unsigned char& inSlot, unsigned char& inPercentDone, uint32_t& inXferID,
                            unsigned char& inStatusID)
{
    ee_gamecpp_server_xfer_status(this, inSlot, inPercentDone, inXferID, inStatusID);
}

// Posts message 0x12 to the UI thread
void EEServer::ServerSlot48()
{
    ee_gamecpp_server_post_12();
}

// Returns the debug out-of-sync handling preference
bool EEServer::GetDebugOOSHandling()
{
    return gGamePreferences.mSettings.mDebugOOSHandling;
}

void EEServer::BeforeRemovingPlayers()
{
}

// ---- the host of ee_netmsg session.rs: ee_game gamecpp server.rs (ee_gamecpp_session_host) over the cases below ----

// ------------------------------------------------------------------------- round 9, lane D: this file's bodies' C++


static_assert(kSlotServer == 0xfe && kSlotNone == 0xff, "gamecpp server.rs SLOT_SERVER, SLOT_NONE");

#define P64(x) ((int64_t)(intptr_t)(x))
#define SS static_cast<EEServer*>((NESynchronousCommunications*)p)
#define SC static_cast<EEClient*>((NESynchronousCommunications*)p)
#define REG0 (*(EEGameOptionsPlayer*)p)
#define REG1 (*(EEGameOptionsPlayer*)a[0])
#define MSG ((NEMessage*)a[0])
#define WSTR(k) (*(UWideString*)a[k])

// ------------------------------------------------------------------------- round 11, lane C: the server's bodies' C++

int64_t EECore11OpC7(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f);

static_assert(kConnectionRemovedByHost == 5 && kMessageUpdatePingStat == 0x7a, "gamecpp session_objs.rs");

#define SV ((EEServer*)p)
#define GOP ((EEGameOptionsPlayer*)p)
#define REQ ((NEMRecord*)a[0])

#define FILESPEC ((FSFileSpec*)a[0])
#define CL ((EEClient*)p)
extern UString gCampaignExtension;          // 0x530b78 (ee/EECampaignFormManager.h, which needs the UI form headers)
// the C++ calls and members of the server's bodies in Rust (gamecpp session_objs.rs): p the server unless noted, one
// statement each
int64_t EECore11OpC2(EeGameCpp inOp, uintptr_t p, const int64_t* a, const float* f)
{
    typedef EeGameCpp O;
    switch (inOp) {
    // the session's frame (a0 the communications, a1 the server flag, a2 a join request's player, a3 its version)
    // the server's members and locks
    case O::C11SvCreateSearchLock: ESVERIFY_AT(TSScheduler::CreateCriticalSection(SV->mSearchForSlotLock) == keseOK, 103);
        break;
    case O::C11SvCreateFastLock: ESVERIFY_AT(TSScheduler::CreateCriticalSection(SV->mFastSelectionLock) == keseOK, 106);
        break;
    case O::C11SvCreateAttemptLock: ESVERIFY_AT(TSScheduler::CreateCriticalSection(SV->mAttemptToRemovePlayerLock) == keseOK, 109);
        break;
    case O::C11SvDestroySearchLock: TSScheduler::DestroyCriticalSection(SV->mSearchForSlotLock);
        break;
    case O::C11SvDestroyFastLock: TSScheduler::DestroyCriticalSection(SV->mFastSelectionLock);
        break;
    case O::C11SvDestroyAttemptLock: TSScheduler::DestroyCriticalSection(SV->mAttemptToRemovePlayerLock);
        break;
    // the sends
    case O::C11SvNewResponse: return P64(SV->NewConnectionResponse((long)a[0], (unsigned char)a[1], (unsigned char)a[2]));
    case O::C11SvXferStatus: SV->ProcessLocalUserInput(new NEMRecord(kNetMessageXferStatus, {(unsigned char)a[0], (unsigned char)a[1], (uint32_t)a[2], (unsigned char)a[3]}), kSlotNone);
        break;
    // a connection request (a0)
    case O::C11RequestFirewall: SV->mBehindFirewall.insert(std::map<unsigned char, bool>::value_type(REQ->GetOriginatingSlot(), REQ->Get<bool>(0)));
        break;
    case O::C11RequestString: *(UWideString*)p = REQ->GetString((uint32_t)a[1]);
        break;
    case O::C11RequestChecksum: return (long long)REQ->Get<uint32_t>(3);
    // a lobby slot's player (p)
    case O::C11PlayerDelete: delete GOP;
        break;
    case O::C11PlayerNameCopy: GOP->mName = ((EEGameOptionsPlayer*)a[0])->mName;
        break;
    case O::C11PlayerNameFromRequest: GOP->mName = REQ->GetString((uint32_t)a[1]);
        break;
    case O::C11OptionsPlayerFields: return P64(static_cast<EeAppOptionsPlayerFields*>(&gWorld.mLobbyOptions.mPlayers[a[0]]));
    // the sounds and the UI
    case O::C11WarningSound: EELoadSound(UString(a[0] == 1 ? "sounds\\OutOfSynch.wav" : "sounds\\Resending.wav"), 0x31, *(unsigned long*)a[1], *(unsigned long*)a[2], 1);
        break;
    case O::C11UiPost12: gUserInterface->GetThread()->Post(0x12, (void*)a[0], (void*)a[1], true);
        break;
    // (EECore9OpD) the C++ calls and members of the session host's body in Rust (gamecpp server.rs; EeGameCpp's lane D section):
    // p the session's communications object (the server or client), a register (an EEGameOptionsPlayer) for the
    // SsReg ops, or unused, one statement each
    // the locks
    case O::SsSearchLock: return P64(SS->mSearchForSlotLock);
    case O::SsAttemptLock: return P64(SS->mAttemptToRemovePlayerLock);
    case O::SsServerFastLock: return P64(SS->mFastSelectionLock);
    case O::SsClientFastLock: return P64(SC->mFastSelectionLock);
    case O::SsSectionEnter: ((TSCriticalSection*)a[0])->Enter();
        break;
    case O::SsSectionLeave: ((TSCriticalSection*)a[0])->Leave();
        break;
    case O::SsPhysicsQueueEnter: gPhysics->mServerMessageQueueLock->Enter();
        break;
    case O::SsPhysicsQueueLeave: gPhysics->mServerMessageQueueLock->Leave();
        break;
    // the facts
    case O::SsMultiplayerGame: return EEIsMultiplayerGame(true);
    case O::SsCitizensDefault: return (long long)gWorldTable.GetLongValue(kWorldStartingCitizensDefault);
    case O::SsVersionMatch: return !(*(const UWideString*)p != gGameVersion);
    case O::SsTime: return (long long)TMGetTime();
    case O::SsFormById: return P64(gUIManager->GetFormByID(a[0]));
    case O::SsCurrentForm: return P64(gUIManager->GetCurrentForm());
    case O::SsFormVisible: return gUIManager->IsFormVisible(gUIManager->GetFormByID(a[0]));
    case O::SsPlayerSendToSlot: return SS->GetPlayerSendToSlot((unsigned char)a[0]);
    // the lobby slot registers (p the register, a0 the other register or the argument)
    case O::SsRegLoadOptions: REG0 = gWorld.mLobbyOptions.mPlayers[a[0]];
        break;
    case O::SsRegLoadLobby: REG0 = gWorld.GetLobbyOptions().mPlayers[a[0]];
        break;
    case O::SsRegLoadReg: REG0 = REG1;
        break;
    case O::SsRegStoreOptions: gWorld.mLobbyOptions.mPlayers[a[0]] = REG0;
        break;
    case O::SsRegStoreLobby: gWorld.GetLobbyOptions().mPlayers[a[0]] = REG0;
        break;
    case O::SsRegNameClear: REG0.mName = "";
        break;
    case O::SsRegNameCopy: REG0.mName = REG1.mName;
        break;
    case O::SsRegNameIcmp: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)REG0.mName),
                                              reinterpret_cast<const unsigned char*>((const char*)REG1.mName)) == 0;
    case O::SsRegNameEq: return REG0.mName == REG1.mName;
    case O::SsRegNameFromMsg: REG0.mName = ((EEMRecord*)a[0])->mString;
        break;
    case O::SsRegNameIcmpPlayer: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)REG0.mName),
                                                    reinterpret_cast<const unsigned char*>((const char*)((EEPlayer*)a[0])->mName)) == 0;
    // the sends
    case O::SsSendFullOptions: gCommunications->ProcessLocalUserInput((NEMessage*)ee_gamecpp_new_full_options(&gWorld.mLobbyOptions, &gWorld.mLobbyOptions.mMapType), (unsigned char)a[0]);
        break;
    case O::SsNewPlayerInfo: return P64(ee_gamecpp_new_full_player(&REG0, &REG0.mName));
    case O::SsMsgSetOriginServer: MSG->SetOriginatingSlot(kSlotServer);
        break;
    case O::SsNewRecord0: return P64(static_cast<NEMessage*>(new EEMRecord((unsigned char)a[0])));
    case O::SsClientAddress: SS->GetClientAddress((unsigned char)a[0], WSTR(1));
        break;
    case O::SsSlotInfoServer: return P64(static_cast<NEMessage*>(new EEMRecord(kMessagePlayerSlotInfo, {(unsigned char)a[0], kSlotServer, SS->mBehindFirewall[kSlotServer], EEGetLocalAddress((NEProtocol*)a[1], gGamePreferences.mSettings.GetNetworkAdapter())})));
    case O::SsSlotInfoRecord: return P64(static_cast<NEMessage*>(new EEMRecord(kMessagePlayerSlotInfo, {(unsigned char)a[0], (unsigned char)a[1], SS->mBehindFirewall[(unsigned char)a[1]], WSTR(2)})));
    case O::SsNewPhysicsTick: return P64(static_cast<NEMessage*>(new NEMRecord(kNetMessagePhysicsTick, {(long long)a[0], (long long)a[1], (long long)a[2], (long long)a[3], (long long)a[4]})));
    case O::SsConnectionCheckResponse: ((NESynchronousCommunications*)p)->ProcessLocalUserInput(new NEMRecord(kNetMessagePlayerConnectionCheckResponse, {(uint32_t)a[0]}), kSlotNone);
        break;
    // the messages (a0)
    case O::SsMsgNeValue: return (long long)static_cast<NEMRecord*>(MSG)->Value((uint32_t)a[1]);
    case O::SsMsgRecord: memcpy((void*)a[1], static_cast<EEMRecord*>(MSG)->mRecord, sizeof(static_cast<EEMRecord*>(MSG)->mRecord));
        break;
    case O::SsMsgInputCount: return static_cast<NEMRecord*>(MSG)->GetNumberOfPlayerInputs();
    case O::SsMsgInput: static_cast<NEMRecord*>(MSG)->GetPlayerInput((unsigned long)a[1], *(NEMessage**)a[2]);
        break;
    case O::SsMsgReference: MSG->Reference();
        break;
    case O::SsMsgExecute: MSG->Execute();
        break;
    case O::SsMsgSetFastId: static_cast<EEMessage*>(MSG)->mFastSelectionID = (unsigned char)a[1];
        break;
    case O::SsMsgIsGame: return EEGameMessageCast(MSG) != NULL;
    case O::SsMsgQueue: gPhysics->QueueServerMessage(MSG);
        break;
    // the user interface
    case O::SsLobbyUpdatePlayer: gUserInterface->PostLobbyUpdatePlayer((long)a[0], 8);
        break;
    case O::SsNewRemovePlayer: return P64(static_cast<EEAction*>(new EEARemovePlayer((unsigned char)a[0], a[1] != 0)));
    case O::SsNewBootClient: return P64(static_cast<EEAction*>(new EEABootClientFromCanceledGame((long)a[0])));
    case O::SsNewServerMigration: return P64(static_cast<EEAction*>(new EEAServerMigration));
    case O::SsNewPauseEvent: return P64(EECreateScreenEvent(EE_SCREENS_MG_PAUSE));
    case O::SsDisplayMessage: gUIManager->DisplayMessage(WSTR(0), true, NULL, a[1] != 0 ? (EEUIFErrorCallback)EECancelGameCallback : NULL, a[2] != 0);
        break;
    case O::SsSprintfName: sprintf(WSTR(0), WSTR(1), (const char*)((EEPlayer*)a[2])->mName);
        break;
    case O::SsOpenForm: gUserInterface->OpenForm(gUIManager->GetFormByID(a[0]));
        break;
    case O::SsPushForm: gUIManager->Push(gUIManager->GetFormByID(a[0]));
        break;
    case O::SsCancelGame: gUserInterface->PostCancelGame();
        break;
    case O::SsCancelCallback: gUserInterface->PostCancelGame();
        break;
    case O::SsLobbyForm: gUserInterface->PostLobbyUpdateForm();
        break;
    case O::SsHostMigrated: gUserInterface->PostHostMigrated();
        break;
    case O::SsTransfer: gUserInterface->PostLobbyShowTransferProgress((long)a[0], (long)a[1]);
        break;
    case O::SsConnectStatus: EELobbyPostConnectStatus(a[0] != 0);
        break;
    case O::SsSprintfRetry: sprintf(WSTR(0), "%s Retry: %ld times", (const char*)WSTR(1), SC->GetNumConnectionTrys());
        break;
    case O::SsSprintfVersions: sprintf(WSTR(0), WSTR(1), (const char*)((NEMRecord*)a[2])->GetString(4), (const char*)gGameVersion);
        break;
    // (EECore9OpD2) the session host's second half (the lobby service, the sounds, the world, the communications, the game start)
    // the lobby service
    case O::SsNewWonInfo: return P64(new EEWonNetGameInfo);
    case O::SsDeleteWonInfo: delete (EEWonNetGameInfo*)p;
        break;
    case O::SsWonGetInfo: ee_won_wonnet_call(gWonNet, EeWonNetCall::GetGameInfo, (intptr_t)a[0], 0, 0);
        break;
    case O::SsWonSetInfo: ee_won_wonnet_call(gWonNet, EeWonNetCall::SetGameInfo, (intptr_t)a[0], 0, 0);
        break;
    case O::SsWonInfoHumans: return P64(&((EEWonNetGameInfo*)a[0])->mHumans);
    case O::SsWonInfoPlayers: return P64(&((EEWonNetGameInfo*)a[0])->mPlayers);
    case O::SsWonJoined: break; // (EEWonNet::PlayerJoined: an empty body)
    case O::SsWonRejoinRoom: ee_won_wonnet_call(gWonNet, EeWonNetCall::RejoinRoom, 0, 0, 0);
        break;
    // the sounds (sSample: the server's last)
    case O::SsSoundLoadServer: return sSample = gSoundManager->Load(UString(a[0] != 0 ? "sounds\\OutOfSynch.wav" : "sounds\\Booted.wav"), 0x31, 1);
    case O::SsSoundPlayServer: gSoundManager->Play(sSample, 1.0f, 0.0f, 1.0f, false, NULL);
        break;
    case O::SsLoadSound: EELoadSound(UString(a[0] != 0 ? "sounds\\OutOfSynch.wav" : "sounds\\Booted.wav"), 0x31, *(unsigned long*)a[1], *(unsigned long*)a[2], 1);
        break;
    // the world (p: an EEPlayer* for the Pl ops)
    case O::SsPlNameFromMsg: static_cast<EEHumanPlayer*>((EEPlayer*)p)->SetName(((EEMRecord*)a[0])->mString);
        break;
    case O::SsWorldReconnect: gWorld.GetPlayer((unsigned long)a[0])->mSlot = (unsigned char)a[1];
        break;
    case O::SsWorldRemove: gWorld.RemoveDisconnectedPlayer((unsigned long)a[0]);
        break;
    case O::SsExecuteSelection: ee_units_player_body(gWorld.GetCurrentPlayer(), EE_UNITS_PLAYER_DO_EXECUTE_SELECTION, (uint64_t)(uintptr_t)(NEMessage*)a[0], 0, 0, 0.0f);
        break;
    // the communications
    case O::SsOpenSaveGame: return EEOpenSaveGameFile((const char*)gWorld.mLobbyOptions.mMapType, a[0] != 0 ? "Saved Games\\" : "Scenarios\\", *(FSFileSpec**)a[1]) == kErrorOK;
    case O::SsXferToClient: SS->XferFileToClient(*(FSFileSpec*)a[0], ((EEPSaveGameHeader*)a[1])->mChecksum, (unsigned char)a[2], *(unsigned long*)a[3], false);
        break;
    // the game start
    case O::SsStartTimeFromMsg: gWorld.mStartTime = ((NEMRecord*)a[0])->Get<uint32_t>(0);
        break;
    case O::SsPhysicsRandom: gPhysics->GetRandom(0L, 0x7fffffffL);
        break;
    case O::SsGetProtocol: NEProtocol::GetProtocol(0, *(NEProtocol**)a[0]);
        break;
    case O::SsProtocolStatus: ((NEProtocol*)a[0])->GetStatus(UWideString(""), 0xffff0000);
        break;
    case O::SsPhysicsPostStart: gPhysics->mThread->Post(0x404, NULL, NULL, true);
        break;
    case O::SsMainGameUiState0: gUIManager->GetMainGameForm()->SetUIState(0);
        break;
    // (EECore11OpC3) the C++ calls and members of the client's bodies in Rust (gamecpp session_objs.rs; EEServer.cpp's EECore11OpC2
    // default): p the client, one statement each
    case O::C11ClCreateLock: ESVERIFY_AT(TSScheduler::CreateCriticalSection(CL->mFastSelectionLock) == keseOK, 67);
        break;
    case O::C11ClDestroyLock: TSScheduler::DestroyCriticalSection(CL->mFastSelectionLock);
        break;
    // (EECore9OpD3) the C++ calls of the client's bodies in Rust (gamecpp server.rs; EEServer.cpp's EECore9OpD2 default): one statement
    // each
    case O::ClNewBootDefault: return P64(static_cast<EEAction*>(new EEABootClientFromCanceledGame));
    case O::ClNameLength: return WSTR(0).GetLength();
    case O::ClExtension: WSTR(1) = WSTR(0).GetIndexedSubstring(WSTR(0).GetLength() - 4, WSTR(0).GetLength());
        break;
    case O::ClExtIsSaved: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)WSTR(0)), reinterpret_cast<const unsigned char*>((const char*)gSavedGameExtension)) == 0;
    case O::ClExtIsScenario: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)WSTR(0)), reinterpret_cast<const unsigned char*>((const char*)gScenarioExtension)) == 0;
    case O::ClExtIsCampaign: return PlatMbsICmp(reinterpret_cast<const unsigned char*>((const char*)WSTR(0)), reinterpret_cast<const unsigned char*>((const char*)gCampaignExtension)) == 0;
    case O::ClFileSetVolume: FILESPEC->SetVolume(gStartupVolume);
        break;
    case O::ClFileSetDirectory: FILESPEC->SetDirectory(gStartupDirectory + "data\\" + (a[1] == 0 ? "Saved Games\\" : a[1] == 1 ? "Scenarios\\" : "Campaigns\\"));
        break;
    case O::ClFileSetFile: FILESPEC->SetFile((const char*)WSTR(1));
        break;
    case O::ClFileFree: delete FILESPEC;
        break;
    case O::ClFileOpenRead: return FILESPEC->Open(kFileAccessRead) == kErrorOK;
    case O::ClFileClose: FILESPEC->Close();
        break;
    case O::ClFileDeleteOnDisk: FILESPEC->Delete();
        break;
    case O::ClFileCreateWrite: return FILESPEC->Create() == kErrorOK && FILESPEC->Open(kFileAccessWrite) == kErrorOK;
    case O::ClTimeoutFormat: WSTR(0) = WSTR(1) + UWideString("  (%d ") + WSTR(2) + UWideString(")");
        break;
    case O::ClSprintfSeconds: sprintf(WSTR(0), WSTR(1), (unsigned long)a[2]);
        break;
    default: return EECore11OpC7(inOp, p, a, f);
    }
    return 0;
}
