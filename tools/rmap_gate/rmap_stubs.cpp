// The little of the engine the generator, the reader and the geometry units reference that the dump tool does not
// compile for real: a console tool needs no scheduler, debugger output or platform layer.
#include <windows.h>
#include <stdio.h>
#include <stdarg.h>
#include <string.h>
#include <mbstring.h>
#include "lle/LowLevelEngine.h"
#include "platform/PlatFile.h"

// (URandom is a header class over ee_base random.rs now)
// (TMGetTime and ESDebugOut are header inlines over Rust now)
// (gStartupVolume and gStartupDirectory are header references to Rust's startup paths: ee_ustring_startup_path)
