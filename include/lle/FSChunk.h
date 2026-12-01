// C:\EEX\Low-Level Engine\File System\FSChunk.h (file name inferred): one compressed FSPersistent in a file: a header
// (major/minor version, tag, size) and the data in an FSMemoryFile. FSChunk.cpp 0x7cb5..0x80b9; vtable 0x1009754c.
// Requires UString and lle/FSFileSpec.h.
#ifndef LLE_FSCHUNK_H
#define LLE_FSCHUNK_H

#include "rust/base/records.h"
#include "rust/base/fs.h"                   // EeFsChunk (rust/crates/ee_base/src/fs/chunk.rs), embedded below
#include "lle/FSMemoryFile.h"
#include "lle/FSRestorable.h"
#include "lle/FSPersistent.h"

// C:\EEX\Low-Level Engine\File System\FSPersistentList.h (file name inferred): the registry of FSPersistent
// prototypes by tag. The registry is Rust's (rust/crates/ee_base/src/fs persistent_list.rs, LLE lane round 2; a lazily
// created singleton holding a std::map before): these inline static members make the prototypes' calls (the game's
// helpers by kind: EEPersistentCall, lle/FSMemoryFile.h; player/tech round 9).
// (Folded here in LLE/UI round 2.)
class LLE_API FSPersistentList {
public:
    // URegisterShutdown hook: deletes every registered prototype, the lowest tag first (inForced is not used)
    static void Shutdown(bool inForced)
    {
        while (void* thePrototype = ee_fs_persistent_take())
            EEPersistentCall(kPersistentOpDelete, thePrototype);
    }
    // registers a prototype under its tag; for a tag already taken deletes it and returns kErrorAlreadyExists
    static long RegisterPersistent(void* inPersistent)
        { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_persistent_register_object(inPersistent); }

    FSPersistentList() = delete;
};

// The class forwards to Rust (rust/crates/ee_base/src/fs/chunk.rs, cppobj.rs: the persistent's calls through
// kFSCppCalls, lle/FSMemoryFile.h).
class LLE_API FSChunk {                     // sizeof 0x1c
public:
    FSChunk() { ee_fs_chunk_init(&this->mState); }                // empty: no header or data loaded
    virtual ~FSChunk() { ee_fs_chunk_free(&this->mState); }
    // implicit copy ctor (0x41b2) and operator= (0x41f1), emitted with File System.cpp's inlines

    // the header if needed, then the chunk data read and decompressed
    long LoadChunkFromFile(FSFile& inFile) { return ee_fs_chunk_load_from_file(&this->mState, &inFile); }
    // the header and the data
    long SaveChunkToFile(FSFile& outFile) { return ee_fs_chunk_save_to_file(&this->mState, &outFile); }
    // saves a persistent object into new compressed chunk data; the save's error when it fails
    long SavePersistentToChunk(unsigned long inMajorVersion, unsigned long inMinorVersion, void* inPersistent)
        { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_chunk_save_persistent(&this->mState, inMajorVersion, inMinorVersion, inPersistent); }

    // The debug-file hooks (a never-set static text mirror, FSDebugFile) and the four static UString labels only it
    // wrote are gone (LLE lane round 1)
    EeFsChunk mState;                       // the header fields and the payload (the C++ copy copies it as before)
};

#endif
