// C:\EEX\Low-Level Engine\File System\FSChunk.h (file name inferred): one compressed FSPersistent in a file: a header
#ifndef LLE_FSCHUNK_H
#define LLE_FSCHUNK_H
#include "rust/base/records.h"
#include "rust/base/fs.h"                   // EeFsChunk (rust/crates/ee_base/src/fs/chunk.rs), embedded below
#include "lle/FSMemoryFile.h"
class LLE_API FSPersistentList {
public:
    static void Shutdown(bool inForced)
    {
        while (void* thePrototype = ee_fs_persistent_take())
            ee_gamecpp_persistent_delete(thePrototype);
    }
    static long RegisterPersistent(void* inPersistent)
        { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_persistent_register_object(inPersistent); }
    FSPersistentList() = delete;
};
class LLE_API FSChunk {                     // sizeof 0x1c
public:
    FSChunk() { ee_fs_chunk_init(&this->mState); }                // empty: no header or data loaded
    ~FSChunk() { ee_fs_chunk_free(&this->mState); }
    long LoadChunkFromFile(FSFile& inFile) { return ee_fs_chunk_load_from_file(&this->mState, &inFile); }
    long SaveChunkToFile(FSFile& outFile) { return ee_fs_chunk_save_to_file(&this->mState, &outFile); }
    long SavePersistentToChunk(unsigned long inMajorVersion, unsigned long inMinorVersion, void* inPersistent)
        { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_chunk_save_persistent(&this->mState, inMajorVersion, inMinorVersion, inPersistent); }
    EeFsChunk mState;                       // the header fields and the payload (the C++ copy copies it as before)
};
#endif
