#ifndef LLE_FSCHUNK_H
#define LLE_FSCHUNK_H
#include "rust/base/records.h"
#include "rust/base/fs.h"
#include "lle/FSFileSpec.h"
class LLE_API FSPersistentList {
public:
    static void Shutdown(bool) { while (void* p = ee_fs_persistent_take()) ee_gamecpp_persistent_delete(p); }
    static long RegisterPersistent(void* p) { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_persistent_register_object(p); }
    FSPersistentList() = delete;
};
class LLE_API FSChunk {
public:
    FSChunk() { ee_fs_chunk_init(&this->mState); }
    ~FSChunk() { ee_fs_chunk_free(&this->mState); }
    long LoadChunkFromFile(FSFile& f) { return ee_fs_chunk_load_from_file(&this->mState, &f); }
    long SaveChunkToFile(FSFile& f) { return ee_fs_chunk_save_to_file(&this->mState, &f); }
    long SavePersistentToChunk(unsigned long ma, unsigned long mi, void* p)
        { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_chunk_save_persistent(&this->mState, ma, mi, p); }
    EeFsChunk mState;
};
#endif
