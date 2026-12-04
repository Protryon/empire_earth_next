#ifdef EE_WON_DRIVER
#include "won_routing_frozen.h"
#elif !defined(EE_WONAPI_WONROUTING_H)
#define EE_WONAPI_WONROUTING_H
namespace WONAPI { class AuthContext; class DirList; }
struct EeWonNet;
extern EeWonNet* gWonNet;
#endif
