// EEDataText: the db tables' text forms (CSV / strict YAML, written by tools/eedata) compiled back into the binary
// db file bytes the loaders read. The compiler is Rust (rust/crates/ee_data, docs/RUST_PLAN.md R2): the C API in
// rust/ee_rust.h, wrapped here for C++. Portable C++ (no platform or engine headers). The game's own loads are Rust
// (ee_game gamecpp db_text.rs); the converter's gate wraps the rest of the C API (tools/eedata/cppgate/eedata_gate_text.h).
// The game's seam, ee_gamecpp_db_find_file (rust/game/gamecpp.h; was EEDataTextFile.cpp's EEDbFindFile), serves a
// table's text form, compiled, as an in-memory file in place of the .dat.
#ifndef EE_DATATEXT_H
#define EE_DATATEXT_H

#include <map>
#include <string>

#include "rust/data/ffi.h"

namespace EEDataText {

inline std::string TakeBytes(EeDataBytes& ioBytes)
{
    std::string out(reinterpret_cast<const char*>(ioBytes.ptr), ioBytes.len);
    ee_data_bytes_free(ioBytes);
    ioBytes.ptr = nullptr;
    ioBytes.len = 0;
    return out;
}

// The game's text (UTF-8) -> a double-quoted YAML scalar: what the text forms read back
inline std::string QuoteText(const std::string& inBytes)
{
    EeDataBytes out{nullptr, 0};
    ee_data_quote_text(reinterpret_cast<const uint8_t*>(inBytes.data()), inBytes.size(), &out);
    return TakeBytes(out);
}

}  // namespace EEDataText

#endif
