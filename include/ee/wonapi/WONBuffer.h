// WONAPI buffer helpers for the game build (full header frozen in tests/won/drv/won_frozen_drv_WONBuffer.h).
#ifndef EE_WONAPI_WONBUFFER_H
#define EE_WONAPI_WONBUFFER_H
#ifdef EE_WON_DRIVER
#include "won_frozen_drv_WONBuffer.h"
#else
#include <stdint.h>
#include <wchar.h>
#include <string>
#include "ee/EEWonNet.h"
#include "rust/won_net/buffer.h"
namespace WONAPI {
inline void WonWideTextSink(void* inText, const void* inChars, size_t inCount)
{ static_cast<std::wstring*>(inText)->assign(static_cast<const wchar_t*>(inChars), inCount); }
inline void WonWideSink(void* inContext, const uint16_t* inUnits, size_t inCount)
{ ee_won_wide_from_utf16_sink(inUnits, inCount, sizeof(wchar_t), WonWideTextSink, inContext); }
}
#endif
#endif
