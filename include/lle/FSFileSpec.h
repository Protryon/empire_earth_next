// C:\EEX\Low-Level Engine\File System\FSFileSpec.h (file name inferred): a file on disk (platform/PlatFile.h).
// The original's vtable 0x10097720 (RTTI .?AVFSFileSpec@@ > FSBasicFile > FSFile); sizeof 0x48 (Default.dll stack local).
// Requires <windows.h> first: CreateDirectory is exported as ?CreateDirectoryA@ (A/W macro). The original's
// FSBasicFile (a file named by volume/directory/file, vtable 0x10097434) between the two had only constructors left
// (LLE round 12 moved its members into FSFile): it is gone, and FSFileSpec derives from FSFile (LLE/UI round 2).
// Whole in Rust (rust/crates/ee_base/src/fs/spec.rs, LLE lane round 5): each member hands the object, from its first
// word on (EeFsSpec; the layout is pinned below), to Rust, which makes the original's platform calls
// in its order. (operator< and GetLengthFromClosedFile, which no caller used, are gone: LLE round 13.)
#ifndef LLE_FSFILESPEC_H
#define LLE_FSFILESPEC_H

#include <stddef.h>   // offsetof
#include <stdio.h>
#include "platform/PlatFile.h"
#include "lle/FSFile.h"     // the base class

class LLE_API FSFileSpec : public FSFile {
public:
    // closed, for the startup directory with no file name
    FSFileSpec() { ee_fs_spec_init(Rec(), Startup(&gStartupVolume), Startup(&gStartupDirectory)); }
    // the path copied; the copy is closed and has no search handle
    FSFileSpec(const FSFileSpec& inSpec) : FSFile(inSpec) {}
    // closed, from a full path split into volume, directory and file name
    FSFileSpec(const UString& inPath)
    {
        ee_fs_spec_init_path(Rec(), reinterpret_cast<const EeFsString*>(&inPath), Startup(&gStartupVolume),
                             Startup(&gStartupDirectory));
    }
    // closes the file or an open directory search (not virtual: an FSFileSpec* that may be a memory file is deleted
    // by FSDeleteFile, lle/FSMemoryFile.h)
    ~FSFileSpec() { ee_fs_spec_finish(Rec()); }
    // the path copied; this one is left closed with no search handle
    FSFileSpec& operator=(const FSFileSpec& inSpec) { ee_fs_spec_assign(Rec(), inSpec.Rec()); return *this; }
};

// FSFile and FSFileSpec are their Rust record from the first word (mReserved, the old vtable pointer's) on (fs spec.rs)
static_assert(sizeof(UString) == sizeof(EeFsString) && sizeof(FSFileSpec) == sizeof(EeFsSpec), "FSFileSpec is an EeFsSpec");
static_assert(offsetof(FSFileSpec, mReserved) == offsetof(EeFsSpec, reserved) && offsetof(FSFileSpec, mVolume) == offsetof(EeFsSpec, volume) && offsetof(FSFileSpec, mFileAccess) == offsetof(EeFsSpec, file_access) &&
              offsetof(FSFileSpec, mIsOpen) == offsetof(EeFsSpec, is_open) && offsetof(FSFileSpec, mKind) == offsetof(EeFsSpec, kind) &&
              offsetof(FSFileSpec, mHandle) == offsetof(EeFsSpec, handle) && offsetof(FSFileSpec, mStream) == offsetof(EeFsSpec, stream),
              "FSFileSpec's layout");

// Records the startup volume and directory (upper case) from the path, or from the current directory when the path
// is empty or not a directory (rust/crates/ee_base/src/fs spec.rs; File System.cpp's until LLE/UI round 7)
inline void FSInitialize(const UString& inPath)
{
    ee_fs_initialize(reinterpret_cast<const EeFsString*>(&inPath), reinterpret_cast<EeFsString*>(&gStartupVolume),
                     reinterpret_cast<EeFsString*>(&gStartupDirectory));
}

#endif
