// A C++ exception never unwinds through a Rust frame (R6 WON round 33). A host op whose statement can throw runs it
// under WonGuard: what it caught is recorded in the WON exception channel (ee_won_net exc.rs, R6 WON round 54: a
// ConfigObjectException's or FileReaderException's text and flag; anything else as an exception_ptr) and the op
// answers kWonThrown; the Rust stops, undoes what the unwinding would have and answers that it threw; the C++ entry
// throws the recorded exception again at one place (WonThrow). Rust code that throws records its exception there too.
#pragma once
#include <stdint.h>
#include <exception>
#include <string>
#include <utility>
#include "rust/won_net/exc.h"

namespace WONAPI {
// Exception record (0x1c bytes); the implicit copy and destructor are the original's helpers.
class ConfigObjectException : public std::exception {
public:
    ConfigObjectException(const std::string& inText, bool inFlag = true) : mText(inText), mFlag(inFlag) {}
    std::string mText; // +08
    bool mFlag;        // +18
};
// the file reads' exception (std::exception's; the destructor is implicit, 0x6a10e0)
class FileReaderException : public std::exception {
public:
    FileReaderException() : std::exception() {}
    FileReaderException(const std::string& inDescription) { this->mDescription = inDescription; }
    std::string mDescription; // 0x08 (thrown by 0x6a1460)
};
static const intptr_t kWonThrown = INTPTR_MIN; // the Rust's EE_WON_THROWN
inline std::exception_ptr& WonPending()
{
    static thread_local std::exception_ptr sPending;
    return sPending;
}
// inside a catch: the exception recorded in the channel; kWonThrown
inline intptr_t WonCaught()
{
    try {
        throw;
    } catch (ConfigObjectException& e) {
        ee_won_exc_set(EeWonExcKind::Config, e.mFlag, (const uint8_t*)e.mText.data(), e.mText.size());
    } catch (FileReaderException& e) {
        ee_won_exc_set(EeWonExcKind::File, false, (const uint8_t*)e.mDescription.data(), e.mDescription.size());
    } catch (...) {
        WonPending() = std::current_exception();
        ee_won_exc_set(EeWonExcKind::Cpp, false, NULL, 0);
    }
    return kWonThrown;
}
// the recorded exception thrown again
[[noreturn]] inline void WonThrow()
{
    std::string aText;
    bool aFlag = false;
    EeWonExcKind k = ee_won_exc_take([](void* c, const uint8_t* b, size_t n) { static_cast<std::string*>(c)->assign((const char*)b, n); }, &aText, &aFlag);
    if (k == EeWonExcKind::Config) throw ConfigObjectException(aText, aFlag);
    if (k == EeWonExcKind::File) throw FileReaderException(aText);
    std::rethrow_exception(std::exchange(WonPending(), nullptr));
}
// f() as the op's answer, or kWonThrown with the exception recorded
template <class F> intptr_t WonGuard(F f)
{
    try {
        return (intptr_t)f();
    } catch (...) {
        return WonCaught();
    }
}
// f() run (no answer: 0), or kWonThrown with the exception recorded
template <class F> intptr_t WonGuardV(F f)
{
    return WonGuard([&] { f(); return 0; });
}
// an op's one guarded statement: the expression's value (or kWonThrown), the statement run (0, or kWonThrown)
#define WON_GUARDED(...) ::WONAPI::WonGuard([&] { return (intptr_t)(__VA_ARGS__); })
#define WON_GUARDED_V(...) ::WONAPI::WonGuardV([&] { __VA_ARGS__; })
// the Rust's answer, the recorded exception thrown again when it is kWonThrown
inline intptr_t WonRethrow(intptr_t inResult)
{
    if (inResult == kWonThrown) WonThrow();
    return inResult;
}
}
