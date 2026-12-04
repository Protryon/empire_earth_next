#ifndef LLE_FSCHUNK_H
#define LLE_FSCHUNK_H
#include "rust/base/records.h"
#include "rust/base/fs.h"
#include "lle/FSFileSpec.h"
class LLE_API FSPersistentList {
public:
    static long RegisterPersistent(void* p) { return ee_fs_cpp_register(&kFSCppCalls), ee_fs_persistent_register_object(p); }
    FSPersistentList() = delete;
};
#endif
