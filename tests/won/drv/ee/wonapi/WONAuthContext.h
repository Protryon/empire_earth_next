// Driver-only wrapper for frozen won_frozen_AuthContext.h
#ifndef EE_WONAPI_WONAUTHCONTEXT_H
#define EE_WONAPI_WONAUTHCONTEXT_H
#include "ee/wonapi/WONDriver.h"
#include "rust/won_net/authlogin.h"
#include "rust/won_net/authobj.h"
#include "rust/won_net/cdkeystore.h"
namespace WONAPI {
#include "won_frozen_AuthContext.h"
}
#endif
